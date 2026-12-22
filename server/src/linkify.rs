//! Turns `[text](https://…)` in a task into a link. Everything else is
//! escaped, so the result is safe to put in a page as HTML.

/// Escapes the characters that have a meaning in HTML.
fn escape(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(c),
        }
    }
}

/// If `text` starts with `[label](url)`, returns the label, the url and
/// the length of the whole link in bytes.
fn link_at(text: &str) -> Option<(&str, &str, usize)> {
    let rest = text.strip_prefix('[')?;
    let label_end = rest.find(']')?;
    let label = &rest[..label_end];
    let rest = rest[label_end + 1..].strip_prefix('(')?;
    let url_end = rest.find(')')?;
    let url = &rest[..url_end];
    let is_web = url.starts_with("http://") || url.starts_with("https://");
    if label.is_empty() || !is_web {
        return None;
    }
    Some((label, url, label.len() + url.len() + 4))
}

pub fn linkify(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;

    while let Some(start) = rest.find('[') {
        escape(&rest[..start], &mut out);
        rest = &rest[start..];
        match link_at(rest) {
            Some((label, url, len)) => {
                out.push_str("<a href=\"");
                escape(url, &mut out);
                out.push_str("\" target=\"_blank\" rel=\"noopener noreferrer\">");
                escape(label, &mut out);
                out.push_str("</a>");
                rest = &rest[len..];
            }
            None => {
                out.push('[');
                rest = &rest[1..];
            }
        }
    }
    escape(rest, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::linkify;
    const ATTRS: &str = r#"target="_blank" rel="noopener noreferrer""#;

    #[test]
    fn plain_text_is_unchanged() {
        assert_eq!(linkify("Buy milk"), "Buy milk");
    }

    #[test]
    fn html_is_escaped() {
        assert_eq!(
            linkify("<script>alert('x')</script> & more"),
            "&lt;script&gt;alert(&#x27;x&#x27;)&lt;/script&gt; &amp; more"
        );
    }

    #[test]
    fn a_link_becomes_an_anchor() {
        assert_eq!(
            linkify("read [the docs](https://example.com/a) today"),
            format!(r#"read <a href="https://example.com/a" {ATTRS}>the docs</a> today"#)
        );
    }

    #[test]
    fn two_links_in_one_task() {
        assert_eq!(
            linkify("[a](http://a.test) and [b](https://b.test)"),
            format!(
                r#"<a href="http://a.test" {ATTRS}>a</a> and <a href="https://b.test" {ATTRS}>b</a>"#
            )
        );
    }

    #[test]
    fn quotes_in_a_url_cannot_break_out_of_the_attribute() {
        let html = linkify(r#"[x](https://a.test/"onmouseover="alert(1))"#);
        assert!(!html.contains(r#"" onmouseover"#) && !html.contains(r#""onmouseover"#));
        assert!(html.contains("&quot;onmouseover=&quot;"));
    }

    #[test]
    fn html_in_the_label_is_escaped() {
        assert_eq!(
            linkify("[<b>x</b>](https://a.test)"),
            format!(r#"<a href="https://a.test" {ATTRS}>&lt;b&gt;x&lt;/b&gt;</a>"#)
        );
    }

    #[test]
    fn only_web_addresses_become_links() {
        assert_eq!(
            linkify("[x](javascript:alert(1))"),
            "[x](javascript:alert(1))"
        );
    }

    #[test]
    fn unfinished_links_stay_as_text() {
        assert_eq!(linkify("[todo] later"), "[todo] later");
        assert_eq!(linkify("a [b](https://c"), "a [b](https://c");
        assert_eq!(linkify("[](https://c.test)"), "[](https://c.test)");
    }

    #[test]
    fn text_with_accents_is_kept() {
        assert_eq!(
            linkify("levar na [autorizada – São Paulo](https://a.test/ç)"),
            format!(r#"levar na <a href="https://a.test/ç" {ATTRS}>autorizada – São Paulo</a>"#)
        );
    }
}
