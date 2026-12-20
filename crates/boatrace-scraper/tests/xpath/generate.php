<?php

/**
 * xpath モジュールの期待値を、PHP 版と同じ DomCrawler の filterXPath から作る。
 *
 *   php generate.php <boatrace-php のパス> ../fixtures | gzip -n -9 > expected.json.gz
 *
 * body の下の末端要素ごとに、位置だけのパスとその変形をいくつか作り、選ばれた要素を並べて
 * 書き出す。要素は html から数えた位置のパス（`body[1]/div[2]`）で表す。あわせて、末端要素の
 * textContent を1回ずつ書き出す（木そのものが同じかを確かめるため）。PHP 版のスクレイパと同じく、
 * ルートの Crawler（文脈は html 要素）から filterXPath をかける。
 */

declare(strict_types=1);

use Symfony\Component\DomCrawler\Crawler;

if ($argc !== 3) {
    fwrite(STDERR, "usage: php generate.php <boatrace-php> <fixtures>\n");
    exit(1);
}

require $argv[1] . '/vendor/autoload.php';

$files = glob($argv[2] . '/*.html');
sort($files);

$expected = [];

foreach ($files as $file) {
    $crawler = new Crawler(null, 'https://www.boatrace.jp/');
    $crawler->addContent((string) file_get_contents($file), 'text/html; charset=utf-8');

    $html = $crawler->getNode(0);
    assert($html instanceof DOMElement && $html->localName === 'html');
    $body = $crawler->filterXPath('descendant-or-self::body')->getNode(0);
    assert($body instanceof DOMElement);

    $locations = new SplObjectStorage();
    collectLocations($html, '', $locations);

    $axisPositions = [];
    $paths = [];
    collectLeafPaths($body, [], $paths);

    $xpaths = [];
    foreach ($paths as [$steps, $leaf]) {
        foreach (variants($steps) as $xpath) {
            $xpaths[$xpath] = true;
        }

        $name = $leaf->localName;
        $axisPositions[$name] ??= documentOrderPositions($crawler, $name);
        $xpaths['descendant-or-self::' . $name] = true;
        $xpaths['descendant-or-self::' . $name . '[' . $axisPositions[$name]->offsetGet($leaf) . ']'] = true;
    }

    $texts = [];
    foreach ($paths as [, $leaf]) {
        $texts[$locations[$leaf]] = $leaf->textContent;
    }

    $cases = [];
    foreach (array_keys($xpaths) as $xpath) {
        $cases[] = [
            'xpath' => $xpath,
            'elements' => $crawler->filterXPath($xpath)->each(fn(Crawler $node): string => $locations[$node->getNode(0)]),
        ];
    }

    $expected[basename($file)] = ['texts' => $texts, 'cases' => $cases];
}

echo json_encode($expected, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";

/**
 * html の下のすべての要素に、html から数えた位置のパスを付ける。
 *
 * @param SplObjectStorage<DOMElement, string> $locations
 */
function collectLocations(DOMElement $element, string $location, SplObjectStorage $locations): void
{
    $positions = [];

    foreach ($element->childNodes as $child) {
        if (!$child instanceof DOMElement) {
            continue;
        }

        $positions[$child->localName] = ($positions[$child->localName] ?? 0) + 1;
        $childLocation = ltrim($location . '/' . $child->localName . '[' . $positions[$child->localName] . ']', '/');
        $locations[$child] = $childLocation;
        collectLocations($child, $childLocation, $locations);
    }
}

/**
 * @param list<array{name: string, position: int}> $steps
 * @param list<array{list<array{name: string, position: int}>, DOMElement}> $paths
 */
function collectLeafPaths(DOMElement $element, array $steps, array &$paths): void
{
    $positions = [];
    $hasChild = false;

    foreach ($element->childNodes as $child) {
        if (!$child instanceof DOMElement) {
            continue;
        }

        $hasChild = true;
        $positions[$child->localName] = ($positions[$child->localName] ?? 0) + 1;
        collectLeafPaths($child, [...$steps, ['name' => $child->localName, 'position' => $positions[$child->localName]]], $paths);
    }

    if (!$hasChild && $steps !== []) {
        $paths[] = [$steps, $element];
    }
}

/**
 * @param list<array{name: string, position: int}> $steps
 * @return list<string>
 */
function variants(array $steps): array
{
    $base = 'descendant-or-self::body';
    $n = count($steps);
    $indexed = array_map(fn(array $step): string => $step['name'] . '[' . $step['position'] . ']', $steps);
    $bare = array_map(fn(array $step): string => $step['name'], $steps);

    // そのまま（1つに決まる）
    $variants = [$base . '/' . implode('/', $indexed)];

    // 最後の段の位置を外す（同じ名前の兄弟がすべて選ばれる）
    $variants[] = $base . '/' . implode('/', [...array_slice($indexed, 0, $n - 1), $bare[$n - 1]]);

    // body から末尾2段までを // で飛ばす（位置は親ごとに数える）
    $variants[] = $base . '//' . implode('/', array_slice($indexed, max(0, $n - 2)));

    if ($n >= 2) {
        // 途中の段の位置を外す（文脈が複数になってから位置を数える）
        $variants[] = $base . '/' . implode('/', [...array_slice($indexed, 0, $n - 2), $bare[$n - 2], $indexed[$n - 1]]);
    }

    if ($n >= 3) {
        // 先頭の段のあとを // で飛ばす
        $variants[] = $base . '/' . $indexed[0] . '//' . implode('/', array_slice($indexed, $n - 2));
    }

    return $variants;
}

/**
 * @return SplObjectStorage<DOMElement, int>
 */
function documentOrderPositions(Crawler $crawler, string $name): SplObjectStorage
{
    $positions = new SplObjectStorage();
    foreach ($crawler->filterXPath('descendant-or-self::' . $name) as $index => $element) {
        $positions[$element] = $index + 1;
    }

    return $positions;
}
