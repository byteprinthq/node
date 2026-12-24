<?php

declare(strict_types=1);

namespace Node;

use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Pterodactyl\Models\Server;

/** What a door says now: the only thing the program asks by itself. */
final class DoorController
{
    public function answer(Request $request): JsonResponse
    {
        [$node, $asked] = Signed::read($request, 'door');
        $server = Server::query()->where('uuid', $asked['server'] ?? '')->where('node_id', $node->id)->first();
        abort_unless($server instanceof Server && is_int($asked['port'] ?? null) && in_array($asked['kind'] ?? null, ['list', 'join'], true), 404);
        $text = static fn (string $key): ?string => is_string($asked[$key] ?? null) ? $asked[$key] : null;

        return new JsonResponse(['answer' => Program::askForDoor($server, $asked['port'], $asked['kind'], $text('name'), $text('address'))]);
    }
}
