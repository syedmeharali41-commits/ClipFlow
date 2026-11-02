use regex::Regex;
use url::Url;

pub fn classify(text: &str) -> &'static str {
    let trimmed = text.trim();
    if !trimmed.contains(char::is_whitespace) {
        if let Ok(url) = Url::parse(trimmed) {
            if matches!(url.scheme(), "https" | "http") && url.host_str().is_some() {
                return "link";
            }
        }
    }
    let code = Regex::new(r"(?m)^\s*(?:(?:export\s+)?(?:async\s+)?(?:function|const|let|var|import|class|interface|type|def|fn|pub\s+fn|use|struct|impl)\s+\w|(?:SELECT|INSERT INTO|CREATE TABLE|UPDATE)\s+|[{}\[\]]\s*[,;]?$|<(?:(?:!DOCTYPE)|(?:html)|(?:div)|(?:script))[\s>])").expect("static classifier expression");
    if code.is_match(trimmed)
        || (serde_json::from_str::<serde_json::Value>(trimmed).is_ok()
            && (trimmed.starts_with('{') || trimmed.starts_with('[')))
    {
        "code"
    } else {
        "text"
    }
}

pub fn title(text: &str, kind: &str) -> String {
    if kind == "link" {
        if let Ok(url) = Url::parse(text.trim()) {
            return format!("{}{}", url.host_str().unwrap_or("Link"), url.path())
                .chars()
                .take(100)
                .collect();
        }
    }
    text.lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("Untitled clip")
        .trim()
        .chars()
        .take(100)
        .collect()
}

pub fn sensitive(text: &str) -> bool {
    let token = text.trim();
    if (16..=128).contains(&token.len())
        && !token.contains(char::is_whitespace)
        && !token.starts_with("http")
    {
        let lower = token.bytes().any(|c| c.is_ascii_lowercase());
        let upper = token.bytes().any(|c| c.is_ascii_uppercase());
        let digit = token.bytes().any(|c| c.is_ascii_digit());
        let symbol = token.bytes().any(|c| !c.is_ascii_alphanumeric());
        let unique: std::collections::HashSet<u8> = token.bytes().collect();
        if lower && upper && digit && symbol && unique.len() >= 12 {
            return true;
        }
    }
    let lowered = text.to_ascii_lowercase();
    if [
        "password=",
        "password:",
        "passwd=",
        "-----begin private key",
        "-----begin rsa private key",
        "authorization: bearer ",
    ]
    .iter()
    .any(|part| lowered.contains(part))
    {
        return true;
    }
    // Credit-card-looking digit sequences must also satisfy Luhn; ordinary numbers stay capturable.
    let candidates = Regex::new(r"\b(?:[0-9][ -]?){13,19}\b").expect("static card expression");
    let found = candidates.find_iter(text).any(|m| {
        let digits: Vec<u32> = m.as_str().chars().filter_map(|c| c.to_digit(10)).collect();
        if !(13..=19).contains(&digits.len()) || digits.iter().all(|d| *d == digits[0]) {
            return false;
        }
        let sum: u32 = digits
            .iter()
            .rev()
            .enumerate()
            .map(|(i, d)| {
                let n = if i % 2 == 1 { d * 2 } else { *d };
                if n > 9 {
                    n - 9
                } else {
                    n
                }
            })
            .sum();
        sum.is_multiple_of(10)
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classifies_urls_and_code_without_misclassifying_prose() {
        assert_eq!(classify("https://example.com/a?q=1"), "link");
        assert_eq!(classify("https://example.com followed by prose"), "text");
        assert_eq!(classify("const value = 1;"), "code");
        assert_eq!(classify("I have {an idea} to share"), "text");
        assert_eq!(classify("{\"answer\":42}"), "code");
    }
    #[test]
    fn sensitive_card_detection_checks_luhn() {
        assert!(sensitive("4111 1111 1111 1111"));
        assert!(!sensitive("4111 1111 1111 1112"));
        assert!(sensitive("password: secret"));
        assert!(sensitive("V9#xq8!T1pL4$uZ2"));
        assert!(!sensitive("https://example.com/MyPage?v=2"));
    }
}
