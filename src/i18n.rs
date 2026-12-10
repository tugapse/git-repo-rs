//! Interface texts in the user's language.
//!
//! The texts live in `assets/locales/<lang>/<namespace>.lang` (kept by `ai localize`) and are
//! embedded at build time by `build.rs`. The language is the first of: the `GIT_REPO_LOCALE`
//! environment variable, the system language (`LANGUAGE`, `LC_ALL`, `LC_MESSAGES`, `LANG`),
//! `en-EN`. A key missing in that language is shown in `en-EN`.

use std::collections::HashMap;
use std::env;
use std::sync::OnceLock;

// const CATALOGS: &[(&str, &str, &str)] = &[(language, namespace, .lang text), ...]
include!(concat!(env!("OUT_DIR"), "/catalogs.rs"));

const DEFAULT_LOCALE: &str = "en-EN";
const LOCALE_ENV: &str = "GIT_REPO_LOCALE";

struct Texts {
    current: HashMap<String, String>,
    default: HashMap<String, String>,
}

static TEXTS: OnceLock<Texts> = OnceLock::new();

/// The text of `key` ("namespace.group.name").
pub fn t(key: &str) -> &'static str {
    let texts = texts();
    match texts.current.get(key).or_else(|| texts.default.get(key)) {
        Some(value) => value.as_str(),
        None => Box::leak(key.to_string().into_boxed_str()), // shows the key, like a missing entry
    }
}

/// The text of `key` with its `{name}` placeholders filled; `{{` and `}}` are literal braces.
pub fn tf(key: &str, args: &[(&str, String)]) -> String {
    let template = t(key);
    let mut out = String::with_capacity(template.len());
    let mut chars = template.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                out.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                out.push('}');
            }
            '{' => {
                let mut name = String::new();
                for c in chars.by_ref() {
                    if c == '}' {
                        break;
                    }
                    name.push(c);
                }
                let field = name.split(':').next().unwrap_or("").trim();
                match args.iter().find(|(n, _)| *n == field) {
                    Some((_, value)) => out.push_str(value),
                    None => {
                        out.push('{');
                        out.push_str(&name);
                        out.push('}');
                    }
                }
            }
            _ => out.push(ch),
        }
    }
    out
}

fn texts() -> &'static Texts {
    TEXTS.get_or_init(|| {
        let locale = preferred_locale();
        Texts { current: load(&locale), default: load(DEFAULT_LOCALE) }
    })
}

fn load(locale: &str) -> HashMap<String, String> {
    let mut entries = HashMap::new();
    for (lang, namespace, text) in CATALOGS {
        if *lang == locale {
            for (key, value) in parse_lang(text) {
                entries.insert(format!("{}.{}", namespace, key), value);
            }
        }
    }
    entries
}

fn available() -> Vec<&'static str> {
    let mut langs: Vec<&'static str> = CATALOGS.iter().map(|(lang, _, _)| *lang).collect();
    langs.sort();
    langs.dedup();
    langs
}

fn preferred_locale() -> String {
    let mut wanted = Vec::new();
    if let Ok(value) = env::var(LOCALE_ENV) {
        wanted.push(value);
    }
    for name in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = env::var(name) {
            wanted.extend(value.split(':').map(String::from));
        }
    }
    let langs = available();
    for raw in wanted {
        if let Some(tag) = normalize(&raw) {
            if let Some(found) = langs.iter().find(|l| l.eq_ignore_ascii_case(&tag)) {
                return found.to_string();
            }
            let language = tag.split('-').next().unwrap_or("").to_lowercase();
            let mut same: Vec<&&str> = langs.iter().filter(|l| l.split('-').next().unwrap_or("").eq_ignore_ascii_case(&language)).collect();
            same.sort_by_key(|l| **l != DEFAULT_LOCALE);
            if let Some(found) = same.first() {
                return found.to_string();
            }
        }
    }
    DEFAULT_LOCALE.to_string()
}

/// "pt_PT.UTF-8" -> "pt-PT"; "C" and "POSIX" -> None.
fn normalize(raw: &str) -> Option<String> {
    let base = raw.split(['.', '@']).next().unwrap_or("").trim();
    if base.is_empty() || base == "C" || base == "POSIX" {
        return None;
    }
    let mut parts = base.split(['_', '-']);
    let language = parts.next()?.to_lowercase();
    if language.len() < 2 || language.len() > 3 || !language.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    Some(match parts.next() {
        Some(region) => format!("{}-{}", language, region.to_uppercase()),
        None => language,
    })
}

/// The `.lang` format: `@[key]` on its own line, the value below it until the next key, `//`
/// comment lines; a value's leading and trailing blank lines and trailing spaces are dropped.
fn parse_lang(text: &str) -> Vec<(String, String)> {
    let mut entries = Vec::new();
    let mut key: Option<String> = None;
    let mut buffer: Vec<&str> = Vec::new();
    let flush = |key: &Option<String>, buffer: &mut Vec<&str>, entries: &mut Vec<(String, String)>| {
        if let Some(k) = key {
            let start = buffer.iter().position(|l| !l.is_empty()).unwrap_or(buffer.len());
            let end = buffer.iter().rposition(|l| !l.is_empty()).map(|i| i + 1).unwrap_or(start);
            entries.push((k.clone(), buffer[start..end].join("\n")));
        }
        buffer.clear();
    };
    for line in text.lines() {
        let stripped = line.trim();
        if stripped.starts_with("//") {
            continue;
        }
        if stripped.starts_with("@[") && stripped.ends_with(']') {
            flush(&key, &mut buffer, &mut entries);
            key = Some(stripped[2..stripped.len() - 1].trim().to_string());
        } else if key.is_some() {
            buffer.push(line.trim_end());
        }
    }
    flush(&key, &mut buffer, &mut entries);
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_like_the_python_reader() {
        let entries = parse_lang("// note\n@[a.b]\n\nLine one\nLine two  \n\n@[c]\nx\n");
        assert_eq!(entries, vec![("a.b".into(), "Line one\nLine two".into()), ("c".into(), "x".into())]);
    }

    #[test]
    fn normalizes_system_tags() {
        assert_eq!(normalize("pt_PT.UTF-8").as_deref(), Some("pt-PT"));
        assert_eq!(normalize("C"), None);
    }
}
