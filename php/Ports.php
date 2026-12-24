<?php

declare(strict_types=1);

namespace Node;

use Pterodactyl\Models\Node;

/** The allocations of a node, and which of them the machine does not open for names and doors yet. */
final class Ports
{
    /** @return array{server_ports: list<string>, kept_ports: list<int>} what a machine is told when its owner connects it or runs `ports` there */
    public static function forMachine(Node $node): array
    {
        $kept = [$node->daemonListen, $node->daemonSFTP, (int) parse_url(config()->string('app.url'), PHP_URL_PORT)];

        return ['server_ports' => self::ranges(self::of($node)), 'kept_ports' => array_values(array_unique(array_filter($kept)))];
    }

    /**
     * New allocations are not in `server_ports` of the machine until its owner adds them: names and doors to them fail with `port_closed`.
     *
     * @param  array<string, mixed>  $info  of the program
     * @return list<string> such as `25565-25570`
     */
    public static function closed(Node $node, array $info): array
    {
        $open = $info['server_ports'] ?? null;
        // Without that setting all are open.
        if (! is_array($open)) {
            return [];
        }
        $open = array_map(static fn (string $range): array => array_map(intval(...), explode('-', $range)), $open);
        $isOpen = static fn (int $port): bool => array_any($open, static fn (array $range): bool => $port >= $range[0] && $port <= ($range[1] ?? $range[0]));

        return self::ranges(array_values(array_filter(self::of($node), static fn (int $port): bool => ! $isOpen($port))));
    }

    /** @return list<int> in order */
    private static function of(Node $node): array
    {
        return $node->allocations()->where('port', '>=', 1024)->distinct()->orderBy('port')->pluck('port')->all();
    }

    /**
     * @param  list<int>  $ports  in order
     * @return list<string> such as `25565-25570`
     */
    private static function ranges(array $ports): array
    {
        $ranges = [];
        foreach ($ports as $port) {
            $last = array_key_last($ranges);
            if ($last !== null && $ranges[$last][1] === $port - 1) {
                $ranges[$last][1] = $port;
            } else {
                $ranges[] = [$port, $port];
            }
        }

        return array_map(static fn (array $range): string => implode('-', array_unique($range)), $ranges);
    }
}
