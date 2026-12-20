//! 水面気象（気温・天候・風速・風向・水温・波高）。直前情報と結果のページで、同じ形のまとまりに書かれる。

use std::sync::LazyLock;

use boatrace_text::to_int;
use boatrace_types::{Weather, WindDirection};
use regex::Regex;
use scraper::Html;

use crate::cell::{parse_float, parse_int};
use crate::filter::{by_xpath, by_xpath_as_pattern};
use crate::pattern::regex;

static WIND_DIRECTION: LazyLock<Regex> = LazyLock::new(|| regex(r"is-wind(\d+)"));

/// 水面気象の値。項目の意味は [`crate::preview::Preview`] の同じ名前の項目を見ること。
pub(crate) struct Readings {
    pub(crate) wind_speed_source: Option<String>,
    pub(crate) wind_speed: Option<i64>,
    pub(crate) wind_direction_source: Option<String>,
    pub(crate) wind_direction: Option<WindDirection>,
    pub(crate) wave_height_source: Option<String>,
    pub(crate) wave_height: Option<i64>,
    pub(crate) weather_source: Option<String>,
    pub(crate) weather: Option<Weather>,
    pub(crate) air_temperature_source: Option<String>,
    pub(crate) air_temperature: Option<f64>,
    pub(crate) water_temperature_source: Option<String>,
    pub(crate) water_temperature: Option<f64>,
}

/// `block` は水面気象のまとまり（項目ごとの `div` が並ぶ要素）の XPath。
pub(crate) fn read(html: &Html, block: &str) -> Readings {
    let text = |path: &str| by_xpath(html, &format!("{block}/{path}"));

    let (wind_speed_source, wind_speed) = parse_int(text("div[3]/div/span[2]"), "m");
    let (wind_direction_source, wind_direction) = parse_wind_direction(by_xpath_as_pattern(
        html,
        &format!("{block}/div[4]/p"),
        "class",
        &WIND_DIRECTION,
    ));
    let (wave_height_source, wave_height) = parse_int(text("div[6]/div/span[2]"), "cm");
    let (weather_source, weather) = parse_weather(text("div[2]/div/span").as_deref());
    let (air_temperature_source, air_temperature) = parse_float(text("div[1]/div/span[2]"), "℃");
    let (water_temperature_source, water_temperature) =
        parse_float(text("div[5]/div/span[2]"), "℃");

    Readings {
        wind_speed_source,
        wind_speed,
        wind_direction_source,
        wind_direction,
        wave_height_source,
        wave_height,
        weather_source,
        weather,
        air_temperature_source,
        air_temperature,
        water_temperature_source,
        water_temperature,
    }
}

fn parse_weather(value: Option<&str>) -> (Option<String>, Option<Weather>) {
    match value.filter(|value| !value.is_empty()) {
        Some(value) => (Some(value.to_owned()), Weather::from_name(value)),
        None => (None, None),
    }
}

/// 風向の画像のクラスから取った番号を読む。
fn parse_wind_direction(value: Option<&str>) -> (Option<String>, Option<WindDirection>) {
    match value.filter(|value| !value.is_empty()) {
        Some(value) => {
            let direction = u8::try_from(to_int(value))
                .ok()
                .and_then(WindDirection::from_number);
            (Some(value.to_owned()), direction)
        }
        None => (None, None),
    }
}

#[cfg(test)]
mod tests {
    use boatrace_types::{Weather, WindDirection};

    use super::{parse_weather, parse_wind_direction};

    #[test]
    fn weather_is_read_by_name() {
        assert_eq!(
            parse_weather(Some("曇り")),
            (Some("曇り".to_owned()), Some(Weather::曇り))
        );
        assert_eq!(parse_weather(Some("雹")), (Some("雹".to_owned()), None));
        assert_eq!(parse_weather(Some("")), (None, None));
    }

    #[test]
    fn wind_direction_is_read_by_number() {
        assert_eq!(
            parse_wind_direction(Some("1")),
            (Some("1".to_owned()), Some(WindDirection::北))
        );
        // 知らない番号でも、番号は source に残る
        assert_eq!(
            parse_wind_direction(Some("18")),
            (Some("18".to_owned()), None)
        );
        assert_eq!(parse_wind_direction(None), (None, None));
    }
}
