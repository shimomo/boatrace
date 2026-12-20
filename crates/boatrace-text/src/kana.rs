//! 全角・半角の変換と、両端の空白の削り方。PHP の `mb_convert_kana()`・`mb_trim()` と同じ結果になるようにしてある。

/// PHP の `mb_convert_kana($value, 'KVas')` と同じ変換をする。
///
/// - `K`・`V`: 半角カナを全角カナにする。濁点・半濁点が続き、組める文字なら1文字にする（`ｶﾞ` → `ガ`）
/// - `a`: 全角の英数字と記号を半角にする（`＂`・`＇`・`＼` は除く）。`−`（U+2212）も `-` にする
/// - `s`: 全角スペースを半角スペースにする
#[must_use]
pub fn to_kana(value: &str) -> String {
    let mut converted = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();

    while let Some(c) = chars.next() {
        if let Some(combined) = chars.peek().and_then(|&mark| with_sound_mark(c, mark)) {
            converted.push(combined);
            chars.next();
        } else {
            converted.push(to_kana_char(c));
        }
    }
    converted
}

/// 半角カナ（U+FF61〜U+FF9F）に対応する全角の文字。
const FULL_WIDTH_KATAKANA: [char; 63] = [
    '。', '「', '」', '、', '・', 'ヲ', 'ァ', 'ィ', 'ゥ', 'ェ', 'ォ', 'ャ', 'ュ', 'ョ', 'ッ', 'ー',
    'ア', 'イ', 'ウ', 'エ', 'オ', 'カ', 'キ', 'ク', 'ケ', 'コ', 'サ', 'シ', 'ス', 'セ', 'ソ', 'タ',
    'チ', 'ツ', 'テ', 'ト', 'ナ', 'ニ', 'ヌ', 'ネ', 'ノ', 'ハ', 'ヒ', 'フ', 'ヘ', 'ホ', 'マ', 'ミ',
    'ム', 'メ', 'モ', 'ヤ', 'ユ', 'ヨ', 'ラ', 'リ', 'ル', 'レ', 'ロ', 'ワ', 'ン', '゛', '゜',
];

fn to_kana_char(c: char) -> char {
    match c {
        '\u{3000}' => ' ',
        '\u{2212}' => '-',
        '\u{FF02}' | '\u{FF07}' | '\u{FF3C}' => c,
        '\u{FF01}'..='\u{FF5D}' => char::from_u32(u32::from(c) - 0xFEE0).unwrap_or(c),
        '\u{FF61}'..='\u{FF9F}' => FULL_WIDTH_KATAKANA[(u32::from(c) - 0xFF61) as usize],
        _ => c,
    }
}

/// 半角カナと、続く半角の濁点（`ﾞ`）・半濁点（`ﾟ`）を組んだ全角の文字。組めなければ `None`。
fn with_sound_mark(c: char, mark: char) -> Option<char> {
    let offset = match (c, mark) {
        ('ｳ', 'ﾞ') => return Some('ヴ'),
        ('ｶ'..='ﾄ' | 'ﾊ'..='ﾎ', 'ﾞ') => 1,
        ('ﾊ'..='ﾎ', 'ﾟ') => 2,
        _ => return None,
    };
    char::from_u32(u32::from(to_kana_char(c)) + offset)
}

/// PHP の `mb_trim($value)` と同じく、両端から空白を削る。
///
/// 削る文字は Unicode の空白に `\0` と U+180E を加えたもの。Rust の [`str::trim`] とはここが違う。
#[must_use]
pub fn trim(value: &str) -> &str {
    value.trim_matches(|c: char| c.is_whitespace() || matches!(c, '\0' | '\u{180E}'))
}

#[cfg(test)]
mod tests {
    use super::{to_kana, trim};

    #[test]
    fn to_kana_converts_half_width_katakana_and_full_width_alphanumerics() {
        assert_eq!(to_kana("ｷｮｳﾃｲ"), "キョウテイ");
        assert_eq!(to_kana("Ａ１級　１２３"), "A1級 123");
        assert_eq!(to_kana("\u{2212}1"), "-1");
    }

    #[test]
    fn to_kana_combines_half_width_katakana_with_a_following_sound_mark() {
        assert_eq!(to_kana("ｶﾞｯﾂ ﾎﾟﾝ ｳﾞ"), "ガッツ ポン ヴ");
        // 濁点を付けられない文字とは組まない
        assert_eq!(to_kana("ﾜﾞ ｶﾟ"), "ワ゛ カ゜");
        // 組むのは直後の1つだけ
        assert_eq!(to_kana("ｶﾞﾞ"), "ガ゛");
    }

    #[test]
    fn trim_removes_unicode_whitespace_and_nul_at_both_ends() {
        assert_eq!(trim("\u{3000}\0 a b\u{A0}\u{180E}\n"), "a b");
        assert_eq!(trim("a\u{3000}b"), "a\u{3000}b");
    }
}
