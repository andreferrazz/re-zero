//! The two languages of the interface, and the per-request preferences
//! (language and theme) that every page needs.

use std::convert::Infallible;

use axum::{extract::FromRequestParts, http::request::Parts};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};

pub const LOCALE_COOKIE: &str = "locale";
pub const THEME_COOKIE: &str = "theme";

/// Every string the interface shows. A language is one constant of this
/// type, so a string missing from one language does not compile.
pub struct Translations {
    pub description: &'static str,

    // Header
    pub sign_out: &'static str,
    pub toggle_theme: &'static str,
    pub switch_language: &'static str,
    pub how_it_works: &'static str,
    pub view_on_github: &'static str,

    // Tasks
    pub add_placeholder: &'static str,
    pub add: &'static str,
    pub empty: &'static str,
    pub dot_title: &'static str,
    pub undot_title: &'static str,
    pub rephrase: &'static str,
    pub delete: &'static str,
    pub done: &'static str,
    pub mark_done: &'static str,
    pub reenter: &'static str,
    pub reenter_title: &'static str,
    pub dotted_header: &'static str,
    pub undot_all: &'static str,
    pub save: &'static str,
    pub cancel: &'static str,

    // Login and signup
    pub login_title: &'static str,
    pub login_subtitle: &'static str,
    pub signup_title: &'static str,
    pub signup_subtitle: &'static str,
    pub username: &'static str,
    pub password: &'static str,
    pub confirm_password: &'static str,
    pub sign_in: &'static str,
    pub create_account: &'static str,
    pub create_an_account: &'static str,
    pub already_have_account: &'static str,
    pub invalid_credentials: &'static str,
    pub too_many_attempts: &'static str,
    pub sign_in_failed: &'static str,
    pub fields_required: &'static str,
    pub passwords_mismatch: &'static str,
    pub username_taken: &'static str,
    pub signup_failed: &'static str,

    // Offline page
    pub offline_title: &'static str,
    pub offline_text: &'static str,
    pub try_again: &'static str,

    // How it works
    pub hiw_title: &'static str,
    pub hiw_back: &'static str,
    pub hiw_what_title: &'static str,
    pub hiw_what_before: &'static str,
    pub hiw_what_after: &'static str,
    pub hiw_principles_title: &'static str,
    /// Each entry is a lead-in shown in bold and the sentence after it.
    pub hiw_principles: [(&'static str, &'static str); 5],
    pub hiw_steps_title: &'static str,
    pub hiw_steps: [(&'static str, &'static str); 6],
    pub hiw_why_title: &'static str,
    pub hiw_why_text: &'static str,
}

pub static EN: Translations = Translations {
    description: "A task management app based on Mark Forster's Resistance Zero system",

    sign_out: "Sign out",
    toggle_theme: "Switch between light and dark",
    switch_language: "Mudar para português",
    how_it_works: "How it works",
    view_on_github: "View on GitHub",

    add_placeholder: "Add a new task...",
    add: "Add",
    empty: "No tasks yet. Add one above.",
    dot_title: "Dot this task",
    undot_title: "Undot this task",
    rephrase: "Rephrase",
    delete: "Delete",
    done: "Done",
    mark_done: "Mark as done",
    reenter: "Re-enter",
    reenter_title: "Re-enter with new text",
    dotted_header: "Dotted tasks",
    undot_all: "Undot all",
    save: "Save",
    cancel: "Cancel",

    login_title: "Login - Re-zero",
    login_subtitle: "Sign in to see your tasks",
    signup_title: "Create account - Re-zero",
    signup_subtitle: "Create an account to start your list",
    username: "Username",
    password: "Password",
    confirm_password: "Confirm password",
    sign_in: "Sign in",
    create_account: "Create account",
    create_an_account: "Create an account",
    already_have_account: "Already have an account? Sign in",
    invalid_credentials: "Invalid credentials",
    too_many_attempts: "Too many attempts, try again in a moment",
    sign_in_failed: "Failed to sign in",
    fields_required: "Username and password are required",
    passwords_mismatch: "Passwords do not match",
    username_taken: "Username already taken",
    signup_failed: "Failed to create account",

    offline_title: "You are offline",
    offline_text: "Re-zero needs a connection to show your tasks.",
    try_again: "Try again",

    hiw_title: "How Re-zero works",
    hiw_back: "Back to tasks",
    hiw_what_title: "What is Resistance Zero?",
    hiw_what_before: "Resistance Zero (Re-zero) is a time management system created by",
    hiw_what_after: ". It is designed to gradually reduce resistance to harder tasks as the \"easy\" tasks around them are completed.",
    hiw_principles_title: "Core Principles",
    hiw_principles: [
        (
            "Identify Zero Resistance:",
            "Read your task list from bottom to top. Dot any task you feel absolutely no resistance to doing.",
        ),
        (
            "Work Bottom-Up:",
            "Execute dotted tasks starting from the end of the list.",
        ),
        (
            "\"Little and Often\":",
            "You don't need to finish a task in one go. If you feel resistance increasing, stop and move on to another task.",
        ),
        (
            "Re-enter Tasks:",
            "If a task wasn't completed, rewrite it at the end of the list.",
        ),
        (
            "Rephrase Resistance:",
            "If a task consistently causes resistance, rephrase it to be smaller, like \"do 5 minutes of...\".",
        ),
    ],
    hiw_steps_title: "How to use this app",
    hiw_steps: [
        (
            "Add tasks:",
            "Type your tasks in the input field at the top. Each task is added to the end of the list.",
        ),
        (
            "Look for zero resistance:",
            "Read your list from bottom to top. Click the circle next to any task you feel no resistance to doing. It will be \"dotted\" and move to the dotted section.",
        ),
        (
            "Work on dotted tasks:",
            "In the dotted section, work on the tasks. Click \"Done\" when a task is finished.",
        ),
        (
            "Re-enter unfinished tasks:",
            "If you didn't finish a task, click \"Re-enter\" to add it back to the end of the list with updated text. The original is marked as completed.",
        ),
        (
            "Rephrase resistant tasks:",
            "If a task keeps causing resistance, click \"Rephrase\" to turn it into something smaller or more approachable.",
        ),
        (
            "Repeat:",
            "After completing a pass, click \"Undot all\" to reset and scan again. The list naturally prioritizes itself as easy tasks are completed and hard tasks are rephrased into manageable pieces.",
        ),
    ],
    hiw_why_title: "Why it works",
    hiw_why_text: "Traditional task systems ask you to prioritize. Re-zero takes the opposite approach: always do what feels easy right now. As easy tasks are removed, the tasks that once seemed hard become the \"easiest remaining\" and resistance drops naturally. Rephrasing resistant tasks into smaller steps further lowers the barrier. Over time, everything gets done.",
};

pub static PT_BR: Translations = Translations {
    description: "Um app de gerenciamento de tarefas baseado no sistema Resistance Zero de Mark Forster",

    sign_out: "Sair",
    toggle_theme: "Alternar entre claro e escuro",
    switch_language: "Switch to English",
    how_it_works: "Como funciona",
    view_on_github: "Ver no GitHub",

    add_placeholder: "Adicionar uma nova tarefa...",
    add: "Adicionar",
    empty: "Nenhuma tarefa ainda. Adicione uma acima.",
    dot_title: "Marcar esta tarefa",
    undot_title: "Desmarcar esta tarefa",
    rephrase: "Reformular",
    delete: "Excluir",
    done: "Concluir",
    mark_done: "Marcar como concluída",
    reenter: "Reinserir",
    reenter_title: "Reinserir com novo texto",
    dotted_header: "Tarefas marcadas",
    undot_all: "Desmarcar todas",
    save: "Salvar",
    cancel: "Cancelar",

    login_title: "Entrar - Re-zero",
    login_subtitle: "Entre para ver suas tarefas",
    signup_title: "Criar conta - Re-zero",
    signup_subtitle: "Crie uma conta para começar sua lista",
    username: "Usuário",
    password: "Senha",
    confirm_password: "Confirmar senha",
    sign_in: "Entrar",
    create_account: "Criar conta",
    create_an_account: "Criar uma conta",
    already_have_account: "Já tem uma conta? Entrar",
    invalid_credentials: "Credenciais inválidas",
    too_many_attempts: "Muitas tentativas, tente novamente em instantes",
    sign_in_failed: "Falha ao entrar",
    fields_required: "Usuário e senha são obrigatórios",
    passwords_mismatch: "As senhas não coincidem",
    username_taken: "Nome de usuário já em uso",
    signup_failed: "Falha ao criar conta",

    offline_title: "Você está offline",
    offline_text: "O Re-zero precisa de conexão para mostrar suas tarefas.",
    try_again: "Tentar novamente",

    hiw_title: "Como o Re-zero funciona",
    hiw_back: "Voltar às tarefas",
    hiw_what_title: "O que é Resistance Zero?",
    hiw_what_before: "Resistance Zero (Re-zero) é um sistema de gerenciamento de tempo criado por",
    hiw_what_after: ". Ele foi projetado para reduzir gradualmente a resistência a tarefas mais difíceis à medida que as tarefas \"fáceis\" ao redor delas são concluídas.",
    hiw_principles_title: "Princípios Fundamentais",
    hiw_principles: [
        (
            "Identifique Resistência Zero:",
            "Leia sua lista de tarefas de baixo para cima. Marque qualquer tarefa que você sinta absolutamente nenhuma resistência em fazer.",
        ),
        (
            "Trabalhe de Baixo para Cima:",
            "Execute as tarefas marcadas começando pelo final da lista.",
        ),
        (
            "\"Pouco e Frequente\":",
            "Você não precisa terminar uma tarefa de uma só vez. Se sentir a resistência aumentando, pare e passe para outra tarefa.",
        ),
        (
            "Reinsira Tarefas:",
            "Se uma tarefa não foi concluída, reescreva-a no final da lista.",
        ),
        (
            "Reformule a Resistência:",
            "Se uma tarefa causa resistência consistentemente, reformule-a para ser menor, como \"fazer 5 minutos de...\".",
        ),
    ],
    hiw_steps_title: "Como usar este app",
    hiw_steps: [
        (
            "Adicione tarefas:",
            "Digite suas tarefas no campo de entrada no topo. Cada tarefa é adicionada ao final da lista.",
        ),
        (
            "Procure resistência zero:",
            "Leia sua lista de baixo para cima. Clique no círculo ao lado de qualquer tarefa que você não sinta resistência em fazer. Ela será \"marcada\" e moverá para a seção de marcadas.",
        ),
        (
            "Trabalhe nas tarefas marcadas:",
            "Na seção de marcadas, trabalhe nas tarefas. Clique em \"Concluir\" quando uma tarefa estiver terminada.",
        ),
        (
            "Reinsira tarefas não concluídas:",
            "Se você não terminou uma tarefa, clique em \"Reinserir\" para adicioná-la de volta ao final da lista com texto atualizado. A original é marcada como concluída.",
        ),
        (
            "Reformule tarefas resistentes:",
            "Se uma tarefa continua causando resistência, clique em \"Reformular\" para transformá-la em algo menor ou mais acessível.",
        ),
        (
            "Repita:",
            "Após completar uma passada, clique em \"Desmarcar todas\" para resetar e escanear novamente. A lista se prioriza naturalmente conforme tarefas fáceis são concluídas e tarefas difíceis são reformuladas em partes gerenciáveis.",
        ),
    ],
    hiw_why_title: "Por que funciona",
    hiw_why_text: "Sistemas tradicionais de tarefas pedem que você priorize. O Re-zero adota a abordagem oposta: sempre faça o que parece fácil agora. Conforme tarefas fáceis são removidas, as tarefas que antes pareciam difíceis se tornam as \"mais fáceis restantes\" e a resistência cai naturalmente. Reformular tarefas resistentes em passos menores reduz ainda mais a barreira. Com o tempo, tudo é feito.",
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Locale {
    En,
    PtBr,
}

impl Locale {
    /// The value used in the cookie, the form and `<html lang>`.
    pub fn code(self) -> &'static str {
        match self {
            Locale::En => "en",
            Locale::PtBr => "pt-BR",
        }
    }

    pub fn from_code(code: &str) -> Option<Locale> {
        match code {
            "en" => Some(Locale::En),
            "pt-BR" => Some(Locale::PtBr),
            _ => None,
        }
    }

    /// The language the toggle switches to.
    pub fn other(self) -> Locale {
        match self {
            Locale::En => Locale::PtBr,
            Locale::PtBr => Locale::En,
        }
    }

    /// The short label on the toggle.
    pub fn label(self) -> &'static str {
        match self {
            Locale::En => "EN",
            Locale::PtBr => "PT",
        }
    }

    pub fn translations(self) -> &'static Translations {
        match self {
            Locale::En => &EN,
            Locale::PtBr => &PT_BR,
        }
    }

    /// Portuguese when the browser's first language is any kind of
    /// Portuguese, English otherwise.
    fn from_accept_language(header: &str) -> Locale {
        let first = header.split(',').next().unwrap_or("").trim();
        if first.to_ascii_lowercase().starts_with("pt") {
            Locale::PtBr
        } else {
            Locale::En
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

impl Theme {
    pub fn code(self) -> &'static str {
        match self {
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }

    fn from_code(code: &str) -> Option<Theme> {
        match code {
            "light" => Some(Theme::Light),
            "dark" => Some(Theme::Dark),
            _ => None,
        }
    }
}

/// What a page needs to know about the person looking at it. It is read
/// from cookies and headers and never fails: anything missing or
/// unexpected falls back to a default.
#[derive(Clone, Copy)]
pub struct Ui {
    pub locale: Locale,
    pub t: &'static Translations,
    /// `None` means no choice was made, and the page follows the system.
    pub theme: Option<Theme>,
}

impl Ui {
    fn from_headers(headers: &axum::http::HeaderMap) -> Ui {
        let jar = CookieJar::from_headers(headers);

        let locale = jar
            .get(LOCALE_COOKIE)
            .and_then(|cookie| Locale::from_code(cookie.value()))
            .unwrap_or_else(|| {
                headers
                    .get(axum::http::header::ACCEPT_LANGUAGE)
                    .and_then(|value| value.to_str().ok())
                    .map_or(Locale::En, Locale::from_accept_language)
            });

        let theme = jar
            .get(THEME_COOKIE)
            .and_then(|cookie| Theme::from_code(cookie.value()));

        Ui {
            locale,
            t: locale.translations(),
            theme,
        }
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Ui {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        Ok(Ui::from_headers(&parts.headers))
    }
}

/// The cookie that remembers a language choice for a year. It is readable
/// by scripts on purpose: it holds a preference, not a secret.
pub fn locale_cookie(locale: Locale) -> Cookie<'static> {
    Cookie::build((LOCALE_COOKIE, locale.code()))
        .path("/")
        .same_site(SameSite::Lax)
        .max_age(time::Duration::days(365))
        .build()
}

#[cfg(test)]
mod tests {
    use axum::http::{HeaderMap, HeaderValue, header};

    use super::*;

    fn headers(pairs: &[(header::HeaderName, &'static str)]) -> HeaderMap {
        let mut map = HeaderMap::new();
        for (name, value) in pairs {
            map.insert(name, HeaderValue::from_static(value));
        }
        map
    }

    #[test]
    fn english_is_the_default() {
        let ui = Ui::from_headers(&HeaderMap::new());
        assert_eq!(ui.locale, Locale::En);
        assert_eq!(ui.theme, None);
    }

    #[test]
    fn a_portuguese_browser_gets_portuguese() {
        for value in ["pt-BR,pt;q=0.9,en;q=0.8", "pt", "PT-pt"] {
            let ui = Ui::from_headers(&headers(&[(header::ACCEPT_LANGUAGE, value)]));
            assert_eq!(ui.locale, Locale::PtBr, "for {value}");
        }
    }

    #[test]
    fn only_the_first_language_counts() {
        let ui = Ui::from_headers(&headers(&[(header::ACCEPT_LANGUAGE, "en-US,pt;q=0.9")]));
        assert_eq!(ui.locale, Locale::En);
    }

    #[test]
    fn the_cookie_wins_over_the_browser() {
        let ui = Ui::from_headers(&headers(&[
            (header::ACCEPT_LANGUAGE, "pt-BR"),
            (header::COOKIE, "locale=en; theme=dark"),
        ]));
        assert_eq!(ui.locale, Locale::En);
        assert_eq!(ui.theme, Some(Theme::Dark));
    }

    #[test]
    fn unknown_cookie_values_are_ignored() {
        let ui = Ui::from_headers(&headers(&[(
            header::COOKIE,
            "locale=fr; theme=\"><script>",
        )]));
        assert_eq!(ui.locale, Locale::En);
        assert_eq!(ui.theme, None);
    }

    #[test]
    fn each_language_points_at_the_other() {
        assert_eq!(Locale::En.other(), Locale::PtBr);
        assert_eq!(Locale::from_code(Locale::PtBr.code()), Some(Locale::PtBr));
    }
}
