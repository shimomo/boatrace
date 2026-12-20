<?php

/**
 * スクレイパの期待出力を、PHP 版のスクレイパをフィクスチャにかけて作る。
 *
 *   php generate.php <boatrace-php のパス> ../fixtures expected
 *
 * 引数とフィクスチャの組は、PHP 版のテストが使っているものに揃えてある（`-without-data` は、
 * データの無いページを渡したときの出力）。`-new-racer`・`-absent-racer`・`-cancelled` は、PHP 版のテストに無い
 * 実際のページで、2026-12-20 に取った。1つの組につき1つの JSON を書き出す。
 *
 * フィクスチャに無いページ（セクションのずれ・値の無いセルなど）は、`rewrites.json` の書き換えを
 * フィクスチャにかけて作る。書き換えは `base` の組の引数とフィクスチャを使い、書き換えた文字列が
 * 書いた回数だけ出てこなければ止まる。Rust 版のテストも同じ `rewrites.json` を読んで同じページを作る。
 *
 * 場の一覧は順も比べるので、`[場番号, 場名]` の並びにして書き出す（JSON のオブジェクトにすると、
 * 読む側で順が失われる）。
 */

declare(strict_types=1);

use Boatrace\Scraper\Scraper;
use Symfony\Component\BrowserKit\HttpBrowser;
use Symfony\Component\HttpClient\MockHttpClient;
use Symfony\Component\HttpClient\Response\MockResponse;

if ($argc !== 4) {
    fwrite(STDERR, "usage: php generate.php <boatrace-php> <fixtures> <output>\n");
    exit(1);
}

require $argv[1] . '/vendor/autoload.php';

[, , $fixtureDir, $outputDir] = $argv;

$odds = ['odds3t.html', 'odds3f.html', 'odds2tf.html', 'oddsk.html', 'oddstf.html'];

$cases = [
    'stadium' => ['stadium', '2026-08-01', null, null, ['stadium.html']],
    'stadium-unknown' => ['stadium', '2026-08-01', null, null, ['stadium-unknown.html']],
    'program' => ['program', '2026-08-01', 22, 1, ['program.html']],
    'program-stabilizer' => ['program', '2017-10-19', 3, 12, ['program-stabilizer.html']],
    'program-course-fixed' => ['program', '2026-08-01', 8, 1, ['program-course-fixed.html']],
    'program-course-fixed-stabilizer' => ['program', '2026-03-03', 24, 1, ['program-course-fixed-stabilizer.html']],
    'program-new-racer' => ['program', '2026-10-31', 23, 1, ['program-new-racer.html']],
    'program-absent-racer' => ['program', '2026-08-17', 13, 4, ['program-absent-racer.html']],
    'program-cancelled' => ['program', '2026-09-22', 9, 9, ['program-cancelled.html']],
    'program-without-data' => ['program', '2026-08-01', 22, 1, ['stadium.html']],
    'preview' => ['preview', '2026-08-01', 22, 1, ['preview.html']],
    'preview-exchange' => ['preview', '2026-05-26', 6, 12, ['preview-exchange.html']],
    'preview-unpublished' => ['preview', '2026-08-07', 2, 1, ['preview-unpublished.html']],
    'preview-without-data' => ['preview', '2026-08-01', 22, 1, ['stadium.html']],
    'odds' => ['odds', '2026-08-01', 22, 1, $odds],
    'odds-without-data' => ['odds', '2026-08-01', 22, 1, array_fill(0, count($odds), 'stadium.html')],
    'result' => ['result', '2026-08-01', 22, 1, ['result.html']],
    'result-special-payout' => ['result', '2026-07-29', 17, 11, ['result-special-payout.html']],
    'result-void-payout' => ['result', '2026-07-22', 9, 10, ['result-void-payout.html']],
    'result-missing-amount' => ['result', '2026-08-01', 22, 1, ['result-missing-amount.html']],
    'result-no-vote-payout' => ['result', '2026-08-04', 12, 3, ['result-no-vote-payout.html']],
    'result-cancelled' => ['result', '2026-09-22', 9, 9, ['result-cancelled.html']],
    'result-without-data' => ['result', '2026-08-01', 22, 1, ['program.html']],
];

$rewrites = json_decode((string) file_get_contents(__DIR__ . '/rewrites.json'), true, flags: JSON_THROW_ON_ERROR);
foreach ($rewrites as $name => $rewrite) {
    $cases[$name] = [...$cases[$rewrite['base']], $rewrite['rewrites']];
}

/**
 * `rewrites.json` の書き換えを順にかける。`from`（文字列）か `pattern`（正規表現）が `count` 回出てこなければ止まる。
 *
 * @param list<array{from?: string, pattern?: string, to: string, count: int}> $replacements
 */
function rewrite(string $html, array $replacements): string
{
    foreach ($replacements as $replacement) {
        if (isset($replacement['pattern'])) {
            $pattern = '/' . str_replace('/', '\\/', $replacement['pattern']) . '/u';
            $count = (int) preg_match_all($pattern, $html);
            $html = (string) preg_replace_callback($pattern, fn(): string => $replacement['to'], $html);
        } else {
            $count = substr_count($html, $replacement['from']);
            $html = str_replace($replacement['from'], $replacement['to'], $html);
        }
        if ($count !== $replacement['count']) {
            throw new RuntimeException(sprintf('%s: found %d times, expected %d', json_encode($replacement, JSON_UNESCAPED_UNICODE), $count, $replacement['count']));
        }
    }

    return $html;
}

Scraper::setMinCallIntervalSeconds(0);

foreach ($cases as $name => [$scraper, $date, $stadiumNumber, $raceNumber, $fixtures]) {
    $pageRewrites = $cases[$name][5] ?? null;
    $browser = new HttpBrowser(new MockHttpClient(array_map(
        fn(string $fixture): MockResponse => new MockResponse(
            rewrite((string) file_get_contents($fixtureDir . '/' . $fixture), $pageRewrites[$fixture] ?? []),
            ['response_headers' => ['content-type' => 'text/html; charset=utf-8']]
        ),
        $fixtures
    )));

    $response = $scraper === 'stadium'
        ? Scraper::scrapeStadium($date, $browser)
        : Scraper::{'scrape' . ucfirst($scraper)}($date, $stadiumNumber, $raceNumber, $browser);

    $case = array_filter([
        'scraper' => $scraper,
        'date' => $date,
        'stadium_number' => $stadiumNumber,
        'race_number' => $raceNumber,
        'fixtures' => $fixtures,
        'rewrites' => $pageRewrites,
    ], fn(mixed $value): bool => $value !== null);
    $value = $response->getValue();
    $case['expected'] = $scraper === 'stadium'
        ? array_map(fn(int $number, string $name): array => [$number, $name], array_keys($value), $value)
        : $value;

    file_put_contents(
        $outputDir . '/' . $name . '.json',
        json_encode(
            $case,
            JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION | JSON_THROW_ON_ERROR
        ) . "\n"
    );
}
