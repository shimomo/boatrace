<?php

/**
 * ボートキャストのスクレイパの期待出力を、PHP 版のスクレイパをフィクスチャにかけて作る。
 *
 *   php generate.php <boatrace-php のパス> ../fixtures expected
 *
 * 組（応答の並び・状態・ヘッダと、引数）は PHP 版のテスト（`tests/Scrapers/*Test.php`）と同じ。1つの組につき1つの
 * JSON を書き出し、返した応答の並び（`responses`）・取りに来た URL の並び（`requests`）・出力（`expected`）を持つ。
 * 応答の `fixture` が null なら本文は空。
 */

declare(strict_types=1);

use Boatrace\BoatcastScraper\Tests\BoatcastScraperFactory;
use Symfony\Component\BrowserKit\HttpBrowser;
use Symfony\Component\HttpClient\MockHttpClient;
use Symfony\Component\HttpClient\Response\MockResponse;

if ($argc !== 4) {
    fwrite(STDERR, "usage: php generate.php <boatrace-php> <fixtures> <output>\n");
    exit(1);
}

require $argv[1] . '/vendor/autoload.php';

[, , $fixtureDir, $outputDir] = $argv;

$forbidden = [null, 403];
$votes = [['vote-hyousu1.txt', 200], ['vote-hyousu2.txt', 200], ['vote-hyousu3.txt', 200]];
$odds = [['odds-od1.txt', 200], ['odds-od2.txt', 200], ['odds-od3.txt', 200]];
$reasons = [$forbidden, ['before-sale.txt', 200], ['cancelled.txt', 200]];
$unexpected = array_fill(0, 3, ['unexpected.txt', 200]);
$fallback = fn(array $files): array => array_merge(...array_map(fn(array $file): array => [$forbidden, $file], $files));

// 名前 => [スクレイパ, 日付, 場番号, レース番号, 発売中だけを取るか, 応答の並び]
$cases = [
    'stadium' => ['stadium', '2026-08-01', null, null, false, [['holding.json', 200]]],
    'stadium-forbidden' => ['stadium', '2026-08-01', null, null, false, [$forbidden]],
    'time-ashiya' => ['time', '2026-08-05', 21, 1, false, [['oriten-ashiya.txt', 200]]],
    'time-kiryu' => ['time', '2026-08-05', 1, 1, false, [['oriten-kiryu.txt', 200]]],
    'time-suminoe' => ['time', '2026-08-05', 12, 1, false, [['oriten-suminoe.txt', 200]]],
    'time-forbidden' => ['time', '2026-08-05', 3, 1, false, [$forbidden]],
    'time-unmeasured' => ['time', '2026-08-05', 21, 1, false, [['oriten-unmeasured.txt', 200]]],
    'time-empty' => ['time', '2026-08-05', 21, 1, false, [[null, 200]]],
    'vote' => ['vote', '2026-08-01', 22, 1, false, $votes],
    'vote-metadata' => ['vote', '2026-08-01', 22, 1, false, [
        ['vote-hyousu1.txt', 200, ['etag' => '"hyousu1"', 'last-modified' => 'Sat, 01 Aug 2026 03:19:05 GMT']],
        ['vote-hyousu2.txt', 200, ['etag' => '"hyousu2"', 'last-modified' => 'Sat, 01 Aug 2026 03:20:11 GMT']],
        ['vote-hyousu3.txt', 200, []],
    ]],
    'vote-fallback-metadata' => ['vote', '2026-08-01', 22, 1, false, [
        [null, 403, ['etag' => '"kakutei-not-used"']],
        ['vote-hyousu1.txt', 200, ['etag' => '"api"']],
        ['vote-hyousu2.txt', 200, ['etag' => '"hyousu2"']],
        ['vote-hyousu3.txt', 200, ['etag' => '"hyousu3"']],
    ]],
    'vote-on-sale-reasons' => ['vote', '2026-08-01', 22, 1, true, $reasons],
    'vote-on-sale-unexpected' => ['vote', '2026-08-01', 22, 1, true, $unexpected],
    'vote-on-sale' => ['vote', '2026-08-01', 22, 1, true, $votes],
    'vote-fallback' => ['vote', '2026-08-01', 22, 1, false, $fallback($votes)],
    'vote-forbidden' => ['vote', '2026-08-01', 22, 1, false, array_fill(0, 6, $forbidden)],
    'odds' => ['odds', '2026-08-01', 22, 1, false, $odds],
    'odds-fallback' => ['odds', '2026-08-01', 22, 1, false, $fallback($odds)],
    'odds-forbidden' => ['odds', '2026-08-01', 22, 1, false, array_fill(0, 6, $forbidden)],
    'odds-on-sale-reasons' => ['odds', '2026-08-01', 22, 1, true, $reasons],
    'odds-on-sale-unexpected' => ['odds', '2026-08-01', 22, 1, true, $unexpected],
    'odds-refunded' => ['odds', '2026-08-06', 9, 7, false, [
        ['odds-refunded-od1.txt', 200], ['odds-refunded-od2.txt', 200], ['odds-refunded-od3.txt', 200],
    ]],
    'odds-onsale' => ['odds', '2026-08-07', 2, 1, false, $fallback([
        ['odds-onsale-od1.txt', 200], ['odds-onsale-od2.txt', 200], ['odds-onsale-od3.txt', 200],
    ])],
];

foreach ($cases as $name => [$scraper, $date, $stadiumNumber, $raceNumber, $onSaleOnly, $responses]) {
    $requests = [];
    $queue = array_map(
        fn(array $response): MockResponse => new MockResponse(
            $response[0] !== null ? (string) file_get_contents($fixtureDir . '/' . $response[0]) : '',
            [
                'http_code' => $response[1],
                'response_headers' => ['content-type' => 'text/plain; charset=utf-8', ...($response[2] ?? [])],
            ]
        ),
        $responses
    );
    $browser = new HttpBrowser(new MockHttpClient(
        function (string $method, string $url) use (&$requests, &$queue): MockResponse {
            $requests[] = $url;

            return array_shift($queue) ?? throw new RuntimeException('no more responses');
        }
    ));

    $expected = match ($scraper) {
        'stadium' => BoatcastScraperFactory::createStadiumScraper()->scrape($date, $browser),
        'time' => BoatcastScraperFactory::createTimeScraper()->scrape($date, $stadiumNumber, $raceNumber, $browser),
        'vote' => BoatcastScraperFactory::createVoteScraper()
            ->scrape($date, $stadiumNumber, $raceNumber, $browser, $onSaleOnly),
        'odds' => BoatcastScraperFactory::createOddsScraper()
            ->scrape($date, $stadiumNumber, $raceNumber, $browser, $onSaleOnly),
    };

    if ($queue !== []) {
        throw new RuntimeException("$name: " . count($queue) . ' responses left');
    }

    $case = [
        'scraper' => $scraper,
        'date' => $date,
        'stadium_number' => $stadiumNumber,
        'race_number' => $raceNumber,
        'on_sale_only' => $onSaleOnly,
        'responses' => array_map(
            fn(array $response): array => [
                'fixture' => $response[0],
                'status' => $response[1],
                'headers' => (object) ($response[2] ?? []),
            ],
            $responses
        ),
        'requests' => $requests,
        'expected' => $expected,
    ];

    file_put_contents(
        $outputDir . '/' . $name . '.json',
        json_encode(
            $case,
            JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION
                | JSON_THROW_ON_ERROR,
        ) . "\n"
    );
}
