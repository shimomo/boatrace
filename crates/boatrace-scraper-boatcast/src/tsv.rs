//! ボートキャストのファイルの TSV。PHP 版の `Tsv::parse()` に当たる。

/// 行ごとにタブで分ける。改行は `\n` と `\r\n` のどちらでもよく、末尾の空行は捨てる。空なら行は無い。
pub(crate) fn parse(text: &str) -> Vec<Vec<&str>> {
    let mut lines: Vec<&str> = text.split('\n').collect();
    // `\r\n` の `\r` だけを外す（最後の行は `\n` が続かないので外さない）
    let last = lines.len() - 1;
    for line in &mut lines[..last] {
        *line = line.strip_suffix('\r').unwrap_or(line);
    }
    while lines.last() == Some(&"") {
        lines.pop();
    }
    lines
        .iter()
        .map(|line| line.split('\t').collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn splits_lines_and_tabs() {
        assert_eq!(
            parse("data=\n1\n3.8\t3.3\n"),
            [vec!["data="], vec!["1"], vec!["3.8", "3.3"]]
        );
    }

    #[test]
    fn accepts_crlf() {
        assert_eq!(parse("data=\r\n2\t3\r\n"), [vec!["data="], vec!["2", "3"]]);
    }

    #[test]
    fn drops_only_trailing_empty_lines() {
        assert_eq!(parse("a\n\nb\n\n\n"), [vec!["a"], vec![""], vec!["b"]]);
    }

    #[test]
    fn keeps_empty_cells() {
        assert_eq!(parse("1.0\t\t\t2.0"), [vec!["1.0", "", "", "2.0"]]);
    }

    /// `\n` が続かない `\r` は残す（PHP 版は `\r\n` だけを `\n` にする）
    #[test]
    fn keeps_a_carriage_return_not_followed_by_a_newline() {
        assert_eq!(parse("a\r\r\nb\r"), [vec!["a\r"], vec!["b\r"]]);
    }

    #[test]
    fn nothing_is_read_from_an_empty_text() {
        assert_eq!(parse(""), Vec::<Vec<&str>>::new());
        assert_eq!(parse("\n\n"), Vec::<Vec<&str>>::new());
    }
}
