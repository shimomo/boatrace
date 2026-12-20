//! 組番の並び。票数とオッズのファイルは、どれもこの順に値を並べる。

const ENTRY_NUMBERS: std::ops::RangeInclusive<u8> = 1..=6;

/// 3連単の組番（`[1着, 2着, 3着]`）を辞書順に。
pub(crate) fn permutations3() -> impl Iterator<Item = [u8; 3]> {
    ENTRY_NUMBERS.flat_map(|first| {
        ENTRY_NUMBERS
            .filter(move |&second| second != first)
            .flat_map(move |second| {
                ENTRY_NUMBERS
                    .filter(move |&third| third != first && third != second)
                    .map(move |third| [first, second, third])
            })
    })
}

/// 2連単の組番（`[1着, 2着]`）を辞書順に。
pub(crate) fn permutations2() -> impl Iterator<Item = [u8; 2]> {
    ENTRY_NUMBERS.flat_map(|first| {
        ENTRY_NUMBERS
            .filter(move |&second| second != first)
            .map(move |second| [first, second])
    })
}

/// 小さい順の3艇の組を辞書順に。
pub(crate) fn ascending3() -> impl Iterator<Item = [u8; 3]> {
    ascending2()
        .flat_map(|[first, second]| (second + 1..=6).map(move |third| [first, second, third]))
}

/// 小さい順の2艇の組を辞書順に。
pub(crate) fn ascending2() -> impl Iterator<Item = [u8; 2]> {
    ENTRY_NUMBERS.flat_map(|first| (first + 1..=6).map(move |second| [first, second]))
}

/// 1艇ずつ。
pub(crate) fn singles() -> impl Iterator<Item = [u8; 1]> {
    ENTRY_NUMBERS.map(|entry_number| [entry_number])
}

#[cfg(test)]
mod tests {
    use super::{ascending2, ascending3, permutations2, permutations3, singles};

    #[test]
    fn combinations_are_in_lexicographic_order() {
        let trifecta: Vec<[u8; 3]> = permutations3().collect();
        assert_eq!(trifecta.len(), 120);
        assert_eq!(
            &trifecta[..5],
            [[1, 2, 3], [1, 2, 4], [1, 2, 5], [1, 2, 6], [1, 3, 2]]
        );
        assert!(trifecta.is_sorted());
        assert_eq!(ascending3().count(), 20);
        assert_eq!(permutations2().count(), 30);
        assert_eq!(ascending2().count(), 15);
        assert_eq!(singles().count(), 6);
        assert!(ascending3().all(|[a, b, c]| a < b && b < c));
    }
}
