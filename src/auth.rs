use anyhow::Result;
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use axum::{
    extract::{FromRef, FromRequestParts},
    http::request::Parts,
    response::Redirect,
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

#[tracing::instrument(level = "debug", skip_all)]
pub fn hash_password(password: &str) -> anyhow::Result<String> {
    let hash = Argon2::default()
        .hash_password(password.as_bytes())
        .map_err(|err| anyhow::anyhow!("could not hash password: {err}"))?;

    Ok(hash.to_string())
}

#[tracing::instrument(level = "debug", skip_all)]
pub fn verify_password(password: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };

    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

#[derive(Debug)]
pub enum CreateUserError {
    UsernameTaken,
    Other(anyhow::Error),
}

#[tracing::instrument(level = "debug", skip_all)]
pub async fn create_user(
    pool: &PgPool,
    username: &str,
    password: &str,
) -> Result<Uuid, CreateUserError> {
    let password_hash = hash_password(password).map_err(CreateUserError::Other)?;

    let result = sqlx::query_scalar!(
        "insert into users (username, password_hash) values ($1, $2) returning id",
        username,
        password_hash
    )
    .fetch_one(pool)
    .await;

    match result {
        Ok(id) => Ok(id),
        Err(sqlx::Error::Database(err)) if err.is_unique_violation() => {
            Err(CreateUserError::UsernameTaken)
        }
        Err(err) => Err(CreateUserError::Other(err.into())),
    }
}

pub struct User {
    pub id: Uuid,
    pub username: String,
}

fn new_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

#[tracing::instrument(level = "debug", skip_all)]
pub async fn create_session(pool: &PgPool, user_id: Uuid) -> sqlx::Result<String> {
    let token = new_token();
    let token_hash = hash_token(&token);

    sqlx::query!(
        "insert into sessions (token_hash, user_id, expires_at) values ($1, $2, now() + interval '30 days')",
        token_hash,
        &user_id
    )
    .execute(pool)
    .await?;

    Ok(token)
}

#[tracing::instrument(level = "debug", skip_all)]
pub async fn find_session_user(pool: &PgPool, token: &str) -> sqlx::Result<Option<User>> {
    let token_hash = hash_token(token);

    sqlx::query_as!(
        User,
        "SELECT u.id, u.username 
        FROM sessions s 
        JOIN users u ON u.id = s.user_id 
        WHERE s.token_hash = $1 AND s.expires_at > NOW()",
        token_hash
    )
    .fetch_optional(pool)
    .await
}

#[tracing::instrument(level = "debug", skip_all)]
pub async fn delete_session(pool: &PgPool, token: &str) -> sqlx::Result<()> {
    let token_hash = hash_token(token);

    sqlx::query!("DELETE FROM sessions WHERE token_hash = $1", token_hash)
        .execute(pool)
        .await?;

    Ok(())
}

#[tracing::instrument(level = "debug", skip_all)]
pub async fn delete_expired_sessions(pool: &PgPool) -> sqlx::Result<u64> {
    let result = sqlx::query!("delete from sessions where expires_at <= now()")
        .execute(pool)
        .await?;

    Ok(result.rows_affected())
}

pub const SESSION_COOKIE: &str = "session";

pub fn session_cookie(token: String) -> Cookie<'static> {
    let secure = std::env::var("COOKIE_SECURE").is_ok_and(|value| value == "true");

    Cookie::build((SESSION_COOKIE, token))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(secure)
        .max_age(time::Duration::days(30))
        .build()
}

pub struct CurrentUser(pub User);

impl<S> FromRequestParts<S> for CurrentUser
where
    PgPool: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = Redirect;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let pool = PgPool::from_ref(state);
        let jar = CookieJar::from_headers(&parts.headers);

        let Some(cookie) = jar.get(SESSION_COOKIE) else {
            return Err(Redirect::to("/login"));
        };

        match find_session_user(&pool, cookie.value()).await {
            Ok(Some(user)) => {
                tracing::Span::current().record("user_id", tracing::field::display(user.id));
                Ok(CurrentUser(user))
            }
            Ok(None) => Err(Redirect::to("/login")),
            Err(err) => {
                tracing::error!(error = %err, "session lookup failed");
                Err(Redirect::to("/login"))
            }
        }
    }
}

#[tracing::instrument(level = "debug", skip_all)]
pub async fn check_credentials(
    pool: &PgPool,
    username: &str,
    password: &str,
) -> sqlx::Result<Option<Uuid>> {
    let row = sqlx::query!(
        "select id, password_hash from users where username = $1",
        username
    )
    .fetch_optional(pool)
    .await?;

    match row {
        Some(row) if verify_password(password, &row.password_hash) => Ok(Some(row.id)),
        Some(_) => Ok(None),
        None => {
            // Spend the same time as a real check, so response time
            // does not reveal whether the username exists.
            let _ = hash_password(password);
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn correct_password_verifies() {
        let hash = hash_password("correct horse").unwrap();
        assert!(verify_password("correct horse", &hash));
    }

    #[test]
    fn wrong_password_is_rejected() {
        let hash = hash_password("correct horse").unwrap();
        assert!(!verify_password("battery staple", &hash));
    }

    #[test]
    fn same_password_hashes_differently() {
        let first = hash_password("correct horse").unwrap();
        let second = hash_password("correct horse").unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn garbage_hash_is_rejected() {
        assert!(!verify_password("correct horse", "not a hash"));
    }

    #[sqlx::test]
    async fn creates_a_user(pool: PgPool) {
        let id = create_user(&pool, "andre", "correct horse").await.unwrap();

        let hash = sqlx::query_scalar!("select password_hash from users where id = $1", id)
            .fetch_one(&pool)
            .await
            .unwrap();

        assert!(verify_password("correct horse", &hash));
    }

    #[sqlx::test]
    async fn duplicate_username_is_rejected(pool: PgPool) {
        create_user(&pool, "andre", "one").await.unwrap();

        let second = create_user(&pool, "andre", "two").await;
        assert!(matches!(second, Err(CreateUserError::UsernameTaken)));
    }

    #[sqlx::test]
    async fn session_finds_its_user(pool: PgPool) {
        let id = create_user(&pool, "andre", "pw").await.unwrap();
        let token = create_session(&pool, id).await.unwrap();

        let user = find_session_user(&pool, &token).await.unwrap().unwrap();
        assert_eq!(user.id, id);
        assert_eq!(user.username, "andre");
    }

    #[sqlx::test]
    async fn unknown_token_finds_nobody(pool: PgPool) {
        let user = find_session_user(&pool, "not a token").await.unwrap();
        assert!(user.is_none());
    }

    #[sqlx::test]
    async fn deleted_session_finds_nobody(pool: PgPool) {
        let id = create_user(&pool, "andre", "pw").await.unwrap();
        let token = create_session(&pool, id).await.unwrap();

        delete_session(&pool, &token).await.unwrap();

        assert!(find_session_user(&pool, &token).await.unwrap().is_none());
    }

    #[sqlx::test]
    async fn expired_session_finds_nobody(pool: PgPool) {
        let id = create_user(&pool, "andre", "pw").await.unwrap();
        let token = create_session(&pool, id).await.unwrap();

        sqlx::query!("update sessions set expires_at = now() - interval '1 second'")
            .execute(&pool)
            .await
            .unwrap();

        assert!(find_session_user(&pool, &token).await.unwrap().is_none());
    }

    #[sqlx::test]
    async fn correct_credentials_return_the_user(pool: PgPool) {
        let id = create_user(&pool, "andre", "pw").await.unwrap();
        let found = check_credentials(&pool, "andre", "pw").await.unwrap();
        assert_eq!(found, Some(id));
    }

    #[sqlx::test]
    async fn wrong_password_returns_nobody(pool: PgPool) {
        create_user(&pool, "andre", "pw").await.unwrap();
        let found = check_credentials(&pool, "andre", "nope").await.unwrap();
        assert_eq!(found, None);
    }

    #[sqlx::test]
    async fn unknown_username_returns_nobody(pool: PgPool) {
        let found = check_credentials(&pool, "ghost", "pw").await.unwrap();
        assert_eq!(found, None);
    }

    #[sqlx::test]
    async fn only_expired_sessions_are_deleted(pool: PgPool) {
        let id = create_user(&pool, "andre", "pw").await.unwrap();
        let expired = create_session(&pool, id).await.unwrap();
        let live = create_session(&pool, id).await.unwrap();

        sqlx::query!(
            "update sessions set expires_at = now() - interval '1 second' where token_hash = $1",
            hash_token(&expired)
        )
        .execute(&pool)
        .await
        .unwrap();

        let removed = delete_expired_sessions(&pool).await.unwrap();

        assert_eq!(removed, 1);
        assert!(find_session_user(&pool, &live).await.unwrap().is_some());
    }
}
