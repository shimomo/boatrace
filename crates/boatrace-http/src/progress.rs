//! 一括取得の進み具合を知らせる口。PHP 版の `Progress` に当たる。
//!
//! 表示はライブラリでは持たない。観測の口（[`crate::Observer`]）と同じく、どう見せるか（端末の進捗バー、ログなど）は
//! 使う側の関心。知らせなくてよければ `&()` を渡す。メソッドはどれも、既定では何もしない。

/// 一括取得の進み具合を受け取る。
pub trait Progress: Send + Sync {
    /// 一括取得を始める。`label` は取るもの（`出走表` など）、`total` は取るレースの数（0 のこともある）。
    fn start(&self, label: &str, total: usize) {
        let _ = (label, total);
    }

    /// 1レースぶん進んだ（取れても取れなくても）。
    fn advance(&self) {}

    /// 一括取得を終えた。
    fn finish(&self, label: &str, total: usize) {
        let _ = (label, total);
    }
}

/// 何も知らせない。
impl Progress for () {}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::Progress;

    /// 受け取った知らせを覚えておく。
    #[derive(Default)]
    struct Recorder(Mutex<Vec<String>>);

    impl Progress for Recorder {
        fn start(&self, label: &str, total: usize) {
            self.0
                .lock()
                .unwrap()
                .push(format!("start {label} {total}"));
        }

        fn advance(&self) {
            self.0.lock().unwrap().push("advance".to_owned());
        }
    }

    #[test]
    fn methods_left_out_do_nothing() {
        let recorder = Recorder::default();
        let progress: &dyn Progress = &recorder;
        progress.start("出走表", 2);
        progress.advance();
        progress.finish("出走表", 2);
        assert_eq!(*recorder.0.lock().unwrap(), ["start 出走表 2", "advance"]);
    }

    #[test]
    fn the_unit_reports_nothing() {
        let progress: &dyn Progress = &();
        progress.start("出走表", 0);
        progress.advance();
        progress.finish("出走表", 0);
    }
}
