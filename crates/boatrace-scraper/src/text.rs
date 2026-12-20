//! 文字列の整え方。PHP 版で使っている関数と同じ結果になるようにしてある。全角・半角の変換と両端の空白の削り方は
//! boatrace-text にある。

/// DomCrawler の `text()` と同じく、ASCII の空白（スペース・`\n`・`\r`・`\t`・`\x0C`）の連続を
/// スペース1つにし、両端から削る。全角スペースやノーブレークスペースはそのまま残す。
pub(crate) fn normalize_whitespace(value: &str) -> String {
    const fn is_ascii_whitespace(c: char) -> bool {
        matches!(c, ' ' | '\n' | '\r' | '\t' | '\x0C')
    }

    let mut normalized = String::with_capacity(value.len());
    let mut words = value
        .split(is_ascii_whitespace)
        .filter(|word| !word.is_empty());
    if let Some(first) = words.next() {
        normalized.push_str(first);
        for word in words {
            normalized.push(' ');
            normalized.push_str(word);
        }
    }
    normalized
}

/// 空文字列を `None` にする。PHP 版の `$value === null || $value === ''` に当たる。
pub(crate) fn non_empty(value: Option<String>) -> Option<String> {
    value.filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::normalize_whitespace;

    #[test]
    fn normalize_whitespace_replaces_each_run_of_ascii_whitespace_with_one_space() {
        assert_eq!(normalize_whitespace("a \n\t b"), "a b");
        assert_eq!(normalize_whitespace("a\tb\nc\rd\x0Ce"), "a b c d e");
        assert_eq!(normalize_whitespace("a b"), "a b");
    }

    #[test]
    fn normalize_whitespace_trims_ascii_whitespace_at_both_ends() {
        assert_eq!(normalize_whitespace("\r\n a b \t"), "a b");
        assert_eq!(normalize_whitespace(" \n "), "");
    }

    #[test]
    fn normalize_whitespace_leaves_other_whitespace_alone() {
        assert_eq!(
            normalize_whitespace("\u{3000}a\u{3000}\u{3000}b\u{A0}\u{A0}c\x0B\x0Bd"),
            "\u{3000}a\u{3000}\u{3000}b\u{A0}\u{A0}c\x0B\x0Bd"
        );
    }
}
