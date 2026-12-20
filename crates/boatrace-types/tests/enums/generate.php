<?php

/**
 * enum の期待値を、PHP 版の `toArray()` から作る。
 *
 *   php generate.php <boatrace-php のパス> > expected.json
 */

declare(strict_types=1);

use Boatrace\Types\Enums\Absence;
use Boatrace\Types\Enums\Grade;
use Boatrace\Types\Enums\Part;
use Boatrace\Types\Enums\Place;
use Boatrace\Types\Enums\Prefecture;
use Boatrace\Types\Enums\Rank;
use Boatrace\Types\Enums\Stadium;
use Boatrace\Types\Enums\Technique;
use Boatrace\Types\Enums\Weather;
use Boatrace\Types\Enums\WindDirection;

if ($argc !== 2) {
    fwrite(STDERR, "usage: php generate.php <boatrace-php>\n");
    exit(1);
}

require $argv[1] . '/vendor/autoload.php';

echo json_encode([
    'Absence' => Absence::toArray(),
    'Grade' => Grade::toArray(),
    'Part' => Part::toArray(),
    'Place' => Place::toArray(),
    'Prefecture' => Prefecture::toArray(),
    'Rank' => Rank::toArray(),
    'Stadium' => Stadium::toArray(),
    'Technique' => Technique::toArray(),
    'Weather' => Weather::toArray(),
    'WindDirection' => WindDirection::toArray(),
], JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR) . "\n";
