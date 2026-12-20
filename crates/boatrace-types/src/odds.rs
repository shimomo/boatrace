//! オッズ。公式サイトとボートキャストの両方で、組番ごとに同じ形で持つ。

/// 組番1つぶんのオッズ。
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Odds<const N: usize> {
    /// 組番（艇番の並び）。3連単・2連単は着順の順、3連複・2連複・拡連複は小さい順
    pub combination: [u8; N],
    /// オッズ。読めなければ `None`
    pub odds: Option<f64>,
}

impl<const N: usize> Odds<N> {
    /// 組番とオッズから作る。
    #[must_use]
    pub const fn new(combination: [u8; N], odds: Option<f64>) -> Self {
        Self { combination, odds }
    }
}

/// 組番1つぶんの、幅のあるオッズ（拡連複・複勝）。
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct RangeOdds<const N: usize> {
    /// 組番（艇番の並び。小さい順）
    pub combination: [u8; N],
    /// オッズの下限と上限。どちらかが読めなければ `None`
    pub odds: Option<OddsRange>,
}

impl<const N: usize> RangeOdds<N> {
    /// 組番とオッズの下限・上限から作る。
    #[must_use]
    pub const fn new(combination: [u8; N], odds: Option<OddsRange>) -> Self {
        Self { combination, odds }
    }
}

/// オッズの下限と上限（`1.7-2.4`）。
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct OddsRange {
    /// 下限
    pub lower_limit: f64,
    /// 上限
    pub upper_limit: f64,
}

impl OddsRange {
    /// 下限と上限から作る。
    #[must_use]
    pub const fn new(lower_limit: f64, upper_limit: f64) -> Self {
        Self {
            lower_limit,
            upper_limit,
        }
    }
}
