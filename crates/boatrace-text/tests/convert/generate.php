<?php

/**
 * convert モジュールの期待値を、PHP 版の Converter（toInt / toFloat / toIntOrNull / toFloatOrNull）から作る。
 *
 *   php generate.php <boatrace-php のパス> ../../../boatrace-scraper/tests/fixtures | gzip -n -9 > expected.json.gz
 *
 * 入力は、境界のケースを並べたものと、公式サイトのフィクスチャ（boatrace-scraper の `tests/fixtures`）の
 * body の下の末端要素について Filter::byXPath が返す文字列のすべて。1つの入力につき、toInt と toFloat の結果、それと `units` の単位ごとの
 * toIntOrNull と toFloatOrNull の結果を書く。小数は INF や丸めの差を落とさないよう、
 * IEEE 754 のビット列（16進）で書く。
 */

declare(strict_types=1);

use Boatrace\Support\Converter\Converter;
use Boatrace\Support\Filter\Filter;
use Symfony\Component\DomCrawler\Crawler;

if ($argc !== 3) {
    fwrite(STDERR, "usage: php generate.php <boatrace-php> <fixtures>\n");
    exit(1);
}

require $argv[1] . '/vendor/autoload.php';

$inputs = [
    '', ' ', '0', '1', '-1', '+1', '-', '+', '.', '-.', 'abc', 'L', 'F',
    '3m', '3cm', '33.0℃', '52.0kg', '0.0', '-0.5', '6.94', '.12', '0.12', '00.12', '-0.05', '-0F.05',
    '1.9', '-1.9', '1.', '.5', '-.5', '+.5', '5.e3', '1e3', '1E3', '1e+3', '1e-3', '1e', '1e+', '2.5e1x',
    ' 12', "\t12", "\n12", "\r12", "\v12", "\f12", '12 ', "12\n", '1 2', '١٢', '１２',
    '0x1A', '0b11', '017', '1_000', '1,000', 'inf', 'INF', 'nan', '-inf', 'infinity',
    '9223372036854775807', '9223372036854775808', '-9223372036854775808', '-9223372036854775809',
    '99999999999999999999', '-99999999999999999999', '1e18', '1e19', '-1e19', '1e308', '1e309', '-1e309',
    '0.1', '0.30000000000000004', '2.2250738585072014e-308', '4.9e-324', '1e-400',
    '123456789012345678901234567890.5', '0.000000000000000000000000000001',
    '11R時点', '18:08現在', 'F.05', 'L .12',
    // is_numeric() は前後の空白を許し、それ以外が残れば数ではない
    '1 ', ' 1 ', "1\t", "1\v", "1\f", "1\r\n", "1\0", "\u{A0}1", "1\u{A0}", '1e5 ', '1.5e3', '1.e3', '.e3', '1e3.5',
    '++1', '+-1', '- 1', '1-', '-0', '-0.0', '00', '007', '0.00',
    // 単位は末尾から1回だけ外す
    'm', 'cm', '℃', 'kg', '歳', '-m', '-cm', '-℃', '-kg', '-歳', '1800m', '1800mm', '3m ', ' 3m', '3 m', '0cm',
    '18.0℃', '52.2kg', '52.0 kg', '52.0kgkg', 'kg52.0', '0.0kg', '-0.5kg', '.5kg', '5.kg', '1e3m', '26歳', '47 歳',
];

$units = ['', 'm', 'cm', '℃', 'kg', '歳'];

$files = glob($argv[2] . '/*.html');
sort($files);

foreach ($files as $file) {
    $crawler = new Crawler(null, 'https://www.boatrace.jp/');
    $crawler->addContent((string) file_get_contents($file), 'text/html; charset=utf-8');
    $body = $crawler->filterXPath('descendant-or-self::body')->getNode(0);
    assert($body instanceof DOMElement);
    collectLeafTexts($crawler, $body, 'descendant-or-self::body', $inputs);
}

$inputs = array_values(array_unique($inputs));

echo json_encode(
    [
        'units' => $units,
        'cases' => array_map(fn(string $input): array => [
            'input' => $input,
            'int' => Converter::toInt($input)->getValue(),
            'float' => floatBits(Converter::toFloat($input)->getValue()),
            'or_null' => array_map(fn(string $unit): array => [
                Converter::toIntOrNull($input, $unit)->getValue(),
                floatBits(Converter::toFloatOrNull($input, $unit)->getValue()),
            ], $units),
        ], $inputs),
    ],
    JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR,
), "\n";

function floatBits(?float $value): ?string
{
    return $value === null ? null : bin2hex(pack('E', $value));
}

/**
 * @param list<string> $inputs
 */
function collectLeafTexts(Crawler $crawler, DOMElement $element, string $xpath, array &$inputs): void
{
    $positions = [];
    $hasChild = false;

    foreach ($element->childNodes as $child) {
        if (!$child instanceof DOMElement) {
            continue;
        }

        $hasChild = true;
        $positions[$child->localName] = ($positions[$child->localName] ?? 0) + 1;
        collectLeafTexts($crawler, $child, $xpath . '/' . $child->localName . '[' . $positions[$child->localName] . ']', $inputs);
    }

    if (!$hasChild) {
        $inputs[] = (string) Filter::byXPath($crawler, $xpath)->getValue();
    }
}
