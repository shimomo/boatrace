<?php

/**
 * filter モジュールの期待値を、PHP 版の Filter から作る。
 *
 *   php generate.php <boatrace-php のパス> ../fixtures | gzip -n -9 > expected.json.gz
 *
 * フィクスチャの body とその下のすべての要素について、位置だけのパスと、Filter::byXPath の結果の
 * ハッシュ（FNV-1a 64）と、属性ごとの Filter::byXPathAsAttribute の結果を書く。文字列は全部で 4MB を
 * 超えるので、ハッシュにしてある。Filter が使う `mb_convert_kana`・`mb_trim` の期待値は、boatrace-text の
 * `tests/kana/generate.php` が作る。
 */

declare(strict_types=1);

use Boatrace\Support\Filter\Filter;
use Symfony\Component\DomCrawler\Crawler;

if ($argc !== 3) {
    fwrite(STDERR, "usage: php generate.php <boatrace-php> <fixtures>\n");
    exit(1);
}

require $argv[1] . '/vendor/autoload.php';

$files = glob($argv[2] . '/*.html');
sort($files);

$fixtures = [];

foreach ($files as $file) {
    $crawler = new Crawler(null, 'https://www.boatrace.jp/');
    $crawler->addContent((string) file_get_contents($file), 'text/html; charset=utf-8');

    $body = $crawler->filterXPath('descendant-or-self::body')->getNode(0);
    assert($body instanceof DOMElement);

    $elements = [];
    collectElements($crawler, $body, 'descendant-or-self::body', $elements);
    $fixtures[basename($file)] = $elements;
}

echo json_encode(
    ['fixtures' => $fixtures],
    JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR,
), "\n";

/**
 * @param list<array{string, string, object}> $elements
 */
function collectElements(Crawler $crawler, DOMElement $element, string $xpath, array &$elements): void
{
    $attributes = [];
    foreach ($element->attributes as $attribute) {
        $attributes[$attribute->name] = Filter::byXPathAsAttribute($crawler, $xpath, $attribute->name)->getValue();
    }

    $elements[] = [$xpath, hash('fnv1a64', (string) Filter::byXPath($crawler, $xpath)->getValue()), (object) $attributes];

    $positions = [];
    foreach ($element->childNodes as $child) {
        if (!$child instanceof DOMElement) {
            continue;
        }

        $positions[$child->localName] = ($positions[$child->localName] ?? 0) + 1;
        collectElements($crawler, $child, $xpath . '/' . $child->localName . '[' . $positions[$child->localName] . ']', $elements);
    }
}
