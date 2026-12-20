//! リクエストの間隔をあける。PHP 版の `Throttler` に当たる。
//!
//! 間隔は、前のリクエストを始めた時点から数える。0.5〜1.5 倍のゆらぎを付けるので、設定した間隔は下限ではなく平均。
//! 順番（錠）は、待っている間も、受け取った側がリクエストを終える（取り直しも含めて）までも持つので、複数のタスク
//! から同時に呼んでも1つずつ進む（並行に投げて迂回できない）。

use std::time::Duration;

use tokio::sync::{Mutex, MutexGuard};
use tokio::time::Instant;

pub(crate) struct Throttler {
    /// 間隔の平均
    interval: Duration,
    /// 間隔に 0.5〜1.5 倍のゆらぎを付けるか
    jitter: bool,
    /// 前の順番が始まった時刻
    last: Mutex<Option<Instant>>,
}

impl Throttler {
    pub(crate) fn new(interval: Duration, jitter: bool) -> Self {
        Self {
            interval,
            jitter,
            last: Mutex::new(None),
        }
    }

    /// 順番を待つ。前の順番が終わり、かつ前の順番が始まってから間隔があくまで待つ（最初の呼び出しは待たない）。
    /// 返す順番を持っている間は、ほかの呼び出しは待つ。
    pub(crate) async fn turn(&self) -> MutexGuard<'_, Option<Instant>> {
        let mut last = self.last.lock().await;
        if let Some(started) = *last
            && let Some(remaining) = self.next_interval().checked_sub(started.elapsed())
        {
            tokio::time::sleep(remaining).await;
        }
        *last = Some(Instant::now());
        last
    }

    /// 次に待つ間隔。ゆらぎを付けるなら、平均の 0.5〜1.5 倍から一様に選ぶ。
    fn next_interval(&self) -> Duration {
        if self.jitter {
            // `mul_f64` は収まらないと panic するので、収まらなければ上限にする
            Duration::try_from_secs_f64(self.interval.as_secs_f64() * (0.5 + fastrand::f64()))
                .unwrap_or(Duration::MAX)
        } else {
            self.interval
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use tokio::time::{Instant, advance};

    use super::Throttler;

    const SECOND: Duration = Duration::from_secs(1);

    #[tokio::test(start_paused = true)]
    async fn the_first_call_does_not_wait() {
        let throttler = Throttler::new(SECOND, false);
        let start = Instant::now();
        drop(throttler.turn().await);
        assert_eq!(start.elapsed(), Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn the_interval_is_counted_from_the_previous_call() {
        let throttler = Throttler::new(SECOND, false);
        drop(throttler.turn().await);
        let start = Instant::now();
        advance(Duration::from_millis(300)).await;
        drop(throttler.turn().await);
        assert_eq!(start.elapsed(), SECOND);
    }

    #[tokio::test(start_paused = true)]
    async fn a_call_after_the_interval_does_not_wait() {
        let throttler = Throttler::new(SECOND, false);
        drop(throttler.turn().await);
        advance(Duration::from_secs(2)).await;
        let start = Instant::now();
        drop(throttler.turn().await);
        assert_eq!(start.elapsed(), Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn a_zero_interval_never_waits() {
        let throttler = Throttler::new(Duration::ZERO, true);
        let start = Instant::now();
        for _ in 0..3 {
            drop(throttler.turn().await);
        }
        assert_eq!(start.elapsed(), Duration::ZERO);
    }

    /// ゆらぎを付けた間隔は 0.5〜1.5 倍に収まり、平均は設定した間隔に近い
    #[tokio::test(start_paused = true)]
    async fn the_jittered_interval_is_between_half_and_one_and_a_half_times() {
        let throttler = Throttler::new(SECOND, true);
        drop(throttler.turn().await);
        let mut intervals = Vec::new();
        for _ in 0..1000 {
            let start = Instant::now();
            drop(throttler.turn().await);
            intervals.push(start.elapsed());
        }
        assert!(
            intervals
                .iter()
                .all(|interval| (SECOND / 2..=SECOND * 3 / 2).contains(interval))
        );
        assert!(intervals.iter().any(|interval| *interval < SECOND * 3 / 4));
        assert!(intervals.iter().any(|interval| *interval > SECOND * 5 / 4));
        let mean = intervals.iter().sum::<Duration>() / 1000;
        assert!(
            (SECOND * 9 / 10..=SECOND * 11 / 10).contains(&mean),
            "{mean:?}"
        );
    }

    /// とても長い間隔にゆらぎを付けても panic しない（収まらなければ上限にする）
    #[test]
    fn a_huge_jittered_interval_does_not_panic() {
        let throttler = Throttler::new(Duration::MAX, true);
        for _ in 0..1000 {
            assert!(throttler.next_interval() >= Duration::MAX / 2);
        }
    }

    /// 順番を持っている間は、間隔が過ぎても次は進まない
    #[tokio::test(start_paused = true)]
    async fn the_next_turn_waits_until_the_previous_one_is_released() {
        let throttler = Arc::new(Throttler::new(SECOND, false));
        let turn = throttler.turn().await;
        let next = {
            let throttler = Arc::clone(&throttler);
            tokio::spawn(async move {
                drop(throttler.turn().await);
                Instant::now()
            })
        };
        let start = Instant::now();
        tokio::time::sleep(SECOND * 5).await;
        drop(turn);
        assert_eq!(next.await.unwrap() - start, SECOND * 5);
    }

    /// 同時に呼んでも、1つずつ間隔をあけて進む
    #[tokio::test(start_paused = true)]
    async fn concurrent_calls_go_one_at_a_time() {
        let throttler = Arc::new(Throttler::new(SECOND, false));
        let start = Instant::now();
        let tasks: Vec<_> = (0..3)
            .map(|_| {
                let throttler = Arc::clone(&throttler);
                tokio::spawn(async move {
                    drop(throttler.turn().await);
                    start.elapsed()
                })
            })
            .collect();
        let mut finished = Vec::new();
        for task in tasks {
            finished.push(task.await.unwrap());
        }
        finished.sort();
        assert_eq!(finished, [Duration::ZERO, SECOND, SECOND * 2]);
    }
}
