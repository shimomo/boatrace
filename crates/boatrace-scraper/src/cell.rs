//! 数のセル。ページに書かれていた文字列と、そこから読んだ値の対にする。

use boatrace_text::{to_float_or_null, to_int_or_null};

use crate::text::non_empty;

/// 数のセル。`unit` はセルの末尾に付く単位で、無ければ空文字列にする。
pub(crate) fn parse_int(value: Option<String>, unit: &str) -> (Option<String>, Option<i64>) {
    let source = non_empty(value);
    let value = source
        .as_deref()
        .and_then(|source| to_int_or_null(source, unit));
    (source, value)
}

/// 数のセル。`unit` はセルの末尾に付く単位で、無ければ空文字列にする。
pub(crate) fn parse_float(value: Option<String>, unit: &str) -> (Option<String>, Option<f64>) {
    let source = non_empty(value);
    let value = source
        .as_deref()
        .and_then(|source| to_float_or_null(source, unit));
    (source, value)
}
