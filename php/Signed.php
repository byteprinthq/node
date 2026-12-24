<?php

declare(strict_types=1);

namespace Node;

use Illuminate\Http\Request;
use Illuminate\Support\Facades\Cache;
use Pterodactyl\Models\Node;

/** What a paired program asks the panel: signed with the key of the pairing, once, for a minute, and for one thing only. */
final class Signed
{
    /** @return array{Node, array<string, mixed>} the node that asks, and its question */
    public static function read(Request $request, string $for): array
    {
        $sent = $request->validate(['question' => ['required', 'string', 'max:2000'], 'key' => ['required', 'string', 'max:400'], 'signature' => ['required', 'string', 'max:400']]);
        $question = base64_decode($sent['question'], true);
        $key = base64_decode($sent['key'], true);
        $signature = base64_decode($sent['signature'], true);
        $asked = is_string($question) ? json_decode($question, true) : null;
        abort_unless(is_array($asked) && is_string($key) && is_string($signature) && is_string($asked['node'] ?? null) && ($asked['for'] ?? null) === $for, 403);

        $node = Node::query()->where('uuid', $asked['node'])->first();
        $link = $node instanceof Node ? new Link($node) : null;
        $known = $link?->isMade() && hash_equals($link->about()['pin'], base64_encode(hash('sha256', $key, true)));
        abort_unless($node instanceof Node && $known, 403);
        $pem = "-----BEGIN PUBLIC KEY-----\n".chunk_split(base64_encode($key), 64, "\n")."-----END PUBLIC KEY-----\n";
        abort_unless(openssl_verify($question, $signature, $pem, OPENSSL_ALGO_SHA384) === 1, 403);

        $once = $asked['once'] ?? null;
        abort_unless(is_int($asked['time'] ?? null) && abs(now()->timestamp - $asked['time']) <= 60 && is_string($once) && preg_match('/^[0-9a-f]{32}$/D', $once) === 1, 403);
        abort_unless(Cache::add('node:door:'.$once, true, 180), 403);

        return [$node, $asked];
    }
}
