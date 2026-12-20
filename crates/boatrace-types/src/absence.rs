enumeration! {
    /// ボートキャストのファイルから値を採れなかった理由。
    ///
    /// 取り直せば埋まるもの（`未公開`・`発売前`）と、永久に埋まらないもの（`中止`）を見分けるために使う。
    pub enum Absence {
        未公開 = 1 => "未公開",
        想定外 = 2 => "想定外",
        発売前 = 3 => "発売前",
        中止 = 4 => "中止",
    }
}

impl Absence {
    /// ファイルの2行目（ステータス）のうち、値を採れることを表すもの（発売中・確定）。
    pub const ON_SALE_STATUS: &'static str = "1";

    /// ファイルの2行目（ステータス）から引く。値を採れるステータスなら `None`。
    ///
    /// ステータス行が無いとき（`None`）と知らないステータスは `想定外` にする。
    #[must_use]
    pub fn from_status(status: Option<&str>) -> Option<Self> {
        match status {
            Some(Self::ON_SALE_STATUS) => None,
            Some("0" | "2" | "") => Some(Self::発売前),
            Some("3") => Some(Self::中止),
            _ => Some(Self::想定外),
        }
    }
}
