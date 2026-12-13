//! Web actions only prepare a destination here. Opening a browser requires a click.
use crate::i18n::tr;
use url::{Host, Url};

fn clean_selection(text: &str) -> &str {
    let mut s = text
        .trim()
        .trim_end_matches(['。', '，', '、', '；', '！', '？', '：', ',', '.']);
    for (left, right) in [
        ('(', ')'),
        ('[', ']'),
        ('<', '>'),
        ('（', '）'),
        ('“', '”'),
        ('「', '」'),
        ('《', '》'),
        ('"', '"'),
        ('\'', '\''),
    ] {
        if let Some(inner) = s.strip_prefix(left).and_then(|t| t.strip_suffix(right)) {
            s = inner.trim();
            break;
        }
    }
    // A closing bracket copied from running prose may be outside the link.
    // Keep matching pairs in paths such as /wiki/Rust_(programming_language).
    for (left, right) in [('(', ')'), ('（', '）'), ('[', ']')] {
        if s.ends_with(right) && s.matches(right).count() > s.matches(left).count() {
            s = s.strip_suffix(right).unwrap();
        }
    }
    s
}

/// Recognize one selected HTTP(S) URL or a bare domain. Never treat the
/// selection as a file name, custom protocol, userinfo or shell command.
pub fn selected_link(text: &str) -> Option<Url> {
    if text.len() > 16384 {
        return None;
    }
    let s = clean_selection(text);
    if s.is_empty()
        || s.chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '\\' | '<' | '>' | '"'))
    {
        return None;
    }
    let explicit = s
        .get(..8)
        .is_some_and(|v| v.eq_ignore_ascii_case("https://"))
        || s.get(..7)
            .is_some_and(|v| v.eq_ignore_ascii_case("http://"));
    let tail = if explicit { s.split_once("://")?.1 } else { s };
    let authority = tail.split(['/', '?', '#']).next()?;
    if authority.is_empty() || authority.contains(['@', '%']) || authority.ends_with(':') {
        return None;
    }
    let parsed = if explicit {
        Url::parse(s)
    } else {
        Url::parse(&format!("https://{s}"))
    }
    .ok()?;
    if !matches!(parsed.scheme(), "http" | "https")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return None;
    }
    match parsed.host()? {
        Host::Domain(d) => {
            if d.len() > 253
                || d.split('.').any(|label| {
                    label.is_empty()
                        || label.len() > 63
                        || label.starts_with('-')
                        || label.ends_with('-')
                        || !label
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                })
            {
                return None;
            }
            if !explicit {
                let (_, suffix) = d.rsplit_once('.')?;
                if suffix.len() < 2
                    || !(suffix.starts_with("xn--")
                        || suffix.bytes().all(|b| b.is_ascii_alphabetic()))
                {
                    return None;
                }
            }
        }
        // Reject numeric strings such as "1234" which URL parsers can
        // reinterpret as shorthand IPv4 addresses.
        Host::Ipv4(ip) if authority.split(':').next()? != ip.to_string() => return None,
        _ => {}
    }
    Some(parsed)
}

pub fn fill_template(template: &str, text: &str) -> Result<String, String> {
    if text.trim().is_empty() {
        return Err(tr("Select some text first.").into());
    }
    let term =
        percent_encoding::utf8_percent_encode(text.trim(), percent_encoding::NON_ALPHANUMERIC);
    let dest = template.replace("{text}", &term.to_string());
    let parsed = Url::parse(&dest).map_err(|_| tr("Invalid URL template."))?;
    if parsed.scheme() != "https"
        || !parsed.has_host()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Err(tr("Use HTTPS without login details.").into());
    }
    Ok(parsed.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalizes_web_links() {
        for (text, expected) in [
            ("  www.example.com  ", "https://www.example.com/"),
            (
                "（example.com/中文）。",
                "https://example.com/%E4%B8%AD%E6%96%87",
            ),
            (
                "<HTTP://EXAMPLE.org:8080/a?x=1&b=%2B#ok>",
                "http://example.org:8080/a?x=1&b=%2B#ok",
            ),
            (
                "https://example.com/wiki/Rust_(language)",
                "https://example.com/wiki/Rust_(language)",
            ),
            ("https://example.org/a).", "https://example.org/a"),
            ("例子.测试", "https://xn--fsqu00a.xn--0zwm56d/"),
            ("http://localhost:8080/", "http://localhost:8080/"),
        ] {
            assert_eq!(selected_link(text).unwrap().as_str(), expected);
        }
    }
    #[test]
    fn ignores_other_selections() {
        for text in [
            "hello world",
            "你好",
            "abc",
            "a@b.com",
            "file:///tmp/example.txt",
            "javascript:alert(1)",
            "mailto:x@example.org",
            "ftp://example.org",
            "data:text/html,a",
            "file:/etc/passwd",
            "www.a.com www.b.com",
            "https://user:pass@example.org",
            "https://a.org/\nb",
            "example.com\\file",
            "/tmp/x.com",
            "//example.org",
            "http:///example.org",
            "1.2",
            "1234",
            "example..com",
            "foo:9000",
            "https://a.org:99999",
            "https://",
            "  ",
        ] {
            assert!(selected_link(text).is_none(), "{text:?}");
        }
    }
}
