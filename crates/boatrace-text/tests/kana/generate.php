<?php

/**
 * to_kana と trim の期待値を、PHP の関数から作る。
 *
 *   php generate.php | gzip -n -9 > expected.json.gz
 *
 * - `kana`: `mb_convert_kana($value, 'KVas')`（Converter::toKana）が変える文字と、その結果。
 *   1文字ずつ（`single`）と、半角カナに濁点・半濁点が続く2文字（`pairs`）
 * - `trim`: `mb_trim()`（Trimmer::trimOrNull）が削る文字
 *
 * 文字はコードポイントの16進（`FF76`）で表す。PHP 版のコードは使わず、PHP そのものの関数だけを呼ぶので、
 * PHP を上げたら作り直すこと。
 */

declare(strict_types=1);

$toKana = fn(string $value): string => mb_convert_kana($value, 'KVas', 'UTF-8');
$codePoints = array_merge(range(0, 0xD7FF), range(0xE000, 0x10FFFF));

$single = [];
foreach ($codePoints as $codePoint) {
    $char = mb_chr($codePoint, 'UTF-8');
    if ($toKana($char) !== $char) {
        $single[sprintf('%04X', $codePoint)] = $toKana($char);
    }
}

$pairs = [];
foreach (range(0xFF61, 0xFF9F) as $first) {
    foreach ([0xFF9E, 0xFF9F] as $second) {
        $pairs[sprintf('%04X %04X', $first, $second)] = $toKana(mb_chr($first, 'UTF-8') . mb_chr($second, 'UTF-8'));
    }
}

$trim = [];
foreach ($codePoints as $codePoint) {
    if (mb_trim(mb_chr($codePoint, 'UTF-8')) === '') {
        $trim[] = sprintf('%04X', $codePoint);
    }
}

echo json_encode(
    ['kana' => ['single' => $single, 'pairs' => $pairs], 'trim' => $trim],
    JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR,
), "\n";
