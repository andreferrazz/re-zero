use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    sync::OnceLock,
};

const FILES: &[&str] = &["static/app.css", "static/htmx.min.js", "static/app.js"];

static VERSION: OnceLock<String> = OnceLock::new();

pub fn version() -> &'static str {
    VERSION.get_or_init(|| {
        let mut hasher = DefaultHasher::new();
        for path in FILES {
            fs::read(path).unwrap_or_default().hash(&mut hasher);
        }
        format!("{:x}", hasher.finish())
    })
}
