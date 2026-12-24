<?php

declare(strict_types=1);

namespace Node;

use Illuminate\Support\Facades\Cache;
use Pterodactyl\Services\Extensions\ExtensionManifest;
use Pterodactyl\Services\Extensions\ExtensionRepository;
use Symfony\Component\Finder\Finder;

/**
 * Which of the extensions that are switched on use the program, by name. Some need it and say so in their manifest,
 * others only use it when it is there, so their code is looked at, once per version.
 */
final class Users
{
    /** @return list<string> */
    public static function names(): array
    {
        return app(ExtensionRepository::class)->enabled()
            ->filter(static fn (ExtensionManifest $one): bool => $one->id !== 'node' && (isset($one->dependencies()['node']) || self::mentions($one)))
            ->map(static fn (ExtensionManifest $one): string => $one->name)
            ->sort(SORT_NATURAL | SORT_FLAG_CASE)->values()->all();
    }

    private static function mentions(ExtensionManifest $one): bool
    {
        return Cache::remember("node:used-by:$one->id:$one->version", now()->addHour(), static function () use ($one): bool {
            $code = $one->path('php');

            return is_dir($code) && (new Finder)->files()->in($code)->name('*.php')->contains('~\bNode\\\\Program\b~')->hasResults();
        });
    }
}
