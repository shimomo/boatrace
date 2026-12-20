//! 開催一覧（`/api_txt/getHoldingList2_日付.json`）。

use boatrace_http::{Client, Transport};
use boatrace_text::to_int;
use boatrace_types::Stadium;
use jiff::civil::Date;
use serde_json::Value;

use crate::Error;
use crate::file::{BASE_URL, exists};

/// その日の開催一覧を取得して読む。一覧が無ければ（403・404）空。
///
/// # Errors
///
/// 一覧を取れなければ（取り直しても送れなかったときや、200・403・404 でない状態のとき）エラーを返す。
pub async fn fetch<T: Transport>(client: &Client<T>, date: Date) -> Result<Vec<Stadium>, Error> {
    let url = format!(
        "{BASE_URL}/api_txt/getHoldingList2_{}.json",
        date.strftime("%Y%m%d")
    );
    let response = client.get(&url).await?;
    if !exists(response.status())? {
        return Ok(Vec::new());
    }
    Ok(parse(&String::from_utf8_lossy(response.body())))
}

/// 開催一覧の JSON から、開催している場を場番号の順に返す。同じ場は1回だけ返す。
///
/// `res_cd` が `0` でなければ空。場番号（`RaceStudiumNo`）は文字列（`"01"`）か整数で書かれ、PHP の `(int)` と
/// 同じく先頭の数を読む。知らない番号や、それ以外の書き方の場は飛ばす。
#[must_use]
pub fn parse(json: &str) -> Vec<Stadium> {
    let Ok(Value::Object(decoded)) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    // PHP 版は `=== 0` で比べるので、整数の 0 だけ（`"0"` や `0.0` は外れ）
    let result_code = decoded.get("res_cd");
    if !result_code.is_some_and(|code| code.is_i64() && code.as_i64() == Some(0)) {
        return Vec::new();
    }
    let holdings: Vec<&Value> = match decoded.get("return_info") {
        Some(Value::Array(holdings)) => holdings.iter().collect(),
        Some(Value::Object(holdings)) => holdings.values().collect(),
        _ => return Vec::new(),
    };

    let mut stadiums: Vec<Stadium> = holdings
        .into_iter()
        .filter_map(|holding| match holding.get("RaceStudiumNo")? {
            Value::String(number) => Some(to_int(number)),
            Value::Number(number) => number.as_i64(),
            _ => None,
        })
        .filter_map(|number| Stadium::from_number(u8::try_from(number).ok()?))
        .collect();
    stadiums.sort();
    stadiums.dedup();
    stadiums
}

#[cfg(test)]
mod tests {
    use boatrace_types::Stadium;

    use super::parse;

    // 期待値は、PHP 版の `StadiumScraper` にかけて確かめたもの

    #[test]
    fn reads_the_stadiums_in_order_of_their_numbers_once_each() {
        assert_eq!(
            parse(
                r#"{"res_cd":0,"return_info":[{"RaceStudiumNo":"22"},{"RaceStudiumNo":1},{"RaceStudiumNo":"22"},
                {"RaceStudiumNo":"99"},{"RaceStudiumNo":"x"},{"RaceStudiumNo":2.0},{"RaceStudiumNo":null},{},"x"]}"#
            ),
            [Stadium::桐生, Stadium::福岡]
        );
    }

    #[test]
    fn reads_the_number_like_a_php_cast() {
        assert_eq!(
            parse(
                r#"{"res_cd":0,"return_info":[{"RaceStudiumNo":" 5"},{"RaceStudiumNo":"7a"},{"RaceStudiumNo":"-1"}]}"#
            ),
            [Stadium::多摩川, Stadium::蒲郡]
        );
    }

    #[test]
    fn reads_holdings_given_as_an_object() {
        assert_eq!(
            parse(r#"{"res_cd":0,"return_info":{"a":{"RaceStudiumNo":"03"}}}"#),
            [Stadium::江戸川]
        );
    }

    #[test]
    fn nothing_is_read_unless_the_result_code_is_the_integer_zero() {
        for json in [
            r#"{"res_cd":"0","return_info":[{"RaceStudiumNo":"01"}]}"#,
            r#"{"res_cd":1,"return_info":[{"RaceStudiumNo":"01"}]}"#,
            r#"{"res_cd":0.0,"return_info":[{"RaceStudiumNo":"01"}]}"#,
            r#"{"res_cd":0,"return_info":null}"#,
            "[0]",
            "not json",
            "",
        ] {
            assert_eq!(parse(json), [], "{json}");
        }
    }
}
