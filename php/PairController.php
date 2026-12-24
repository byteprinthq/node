<?php

declare(strict_types=1);

namespace Node;

use Illuminate\Contracts\Encryption\DecryptException;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Http\Response;
use Illuminate\Support\Facades\Cache;
use Illuminate\Support\Facades\Crypt;
use Illuminate\Support\Str;
use Pterodactyl\Facades\Activity;
use Pterodactyl\Models\Node;
use Symfony\Component\HttpFoundation\BinaryFileResponse;

/** What a machine asks before the panel knows it: the installer, the program, and once the pairing with a code. Later: which ports there are. */
final class PairController
{
    public const int MINUTES = 15;

    private const array KINDS = ['x86_64', 'aarch64'];

    /** Is there a key the releases are signed with? */
    public static function isSigned(): bool
    {
        return trim((string) @file_get_contents(dirname(__DIR__).'/resources/release-key.pub')) !== '';
    }

    public function script(): Response
    {
        $panel = rtrim(config()->string('app.url'), '/');
        // Both become part of a shell script that runs as root.
        abort_unless(preg_match('~^https?://[A-Za-z0-9.\-\[\]:]+(/[A-Za-z0-9._\-/]*)?$~D', $panel) === 1, 500, 'The address of the panel (APP_URL) cannot be used in a script.');
        $sums = [];
        foreach (self::KINDS as $kind) {
            $file = self::file($kind);
            $sums["SUM_$kind"] = is_file($file) ? hash_file('sha256', $file) : 'none';
        }
        $script = strtr((string) file_get_contents(dirname(__DIR__).'/resources/install.sh'), ['@PANEL@' => $panel, '@SUM_x86_64@' => $sums['SUM_x86_64'], '@SUM_aarch64@' => $sums['SUM_aarch64']]);

        return new Response($script, 200, ['Content-Type' => 'text/plain; charset=utf-8', 'Cache-Control' => 'no-store']);
    }

    public function program(string $kind): BinaryFileResponse
    {
        // The list of the release and its signature travel the same way. Who made them is checked on the machine.
        $file = in_array($kind, ['SHA256SUMS', 'SHA256SUMS.sig'], true) ? dirname(__DIR__)."/bin/$kind" : self::file($kind);
        abort_unless((in_array($kind, self::KINDS, true) || str_starts_with($kind, 'SHA256SUMS')) && is_file($file), 404);

        return new BinaryFileResponse($file, 200, ['Content-Type' => 'application/octet-stream', 'Cache-Control' => 'no-store']);
    }

    public function pair(Request $request): JsonResponse
    {
        $wanted = $request->validate([
            'code' => ['required', 'string', 'size:40', 'alpha_num:ascii'],
            'pin' => ['required', 'string', 'regex:~^[A-Za-z0-9+/]{43}=$~D'],
            'port' => ['required', 'integer', 'between:1,65535'],
            'version' => ['required', 'string', 'regex:~^\d+\.\d+\.\d+$~D'],
            'arch' => ['required', 'string', 'in:'.implode(',', self::KINDS)],
        ]);
        $node = self::redeem($wanted['code']);
        if (! $node instanceof Node) {
            // Always as JSON: the installer reads this sentence out, and does not say that it wants JSON.
            return new JsonResponse(['message' => 'This code was used already, or has run out. Copy a new command from the page Node of the panel.'], 403);
        }

        $key = (new Link($node))->make($wanted['pin'], (int) $wanted['port'], $wanted['version'], $wanted['arch']);
        Program::on($node)->lookAgain();
        Activity::event('node:program.connect')->subject($node)->property(['name' => $node->name, 'ip' => $request->ip()])->log();

        return new JsonResponse([
            'node' => $node->uuid,
            'panel_key' => $key,
            ...Ports::forMachine($node),
            'own_names' => array_values(array_unique(array_filter([$node->fqdn, (string) parse_url(config()->string('app.url'), PHP_URL_HOST)]))),
        ]);
    }

    /** For `byteprint-node ports`, which the owner of the machine runs there. */
    public function ports(Request $request): JsonResponse
    {
        [$node] = Signed::read($request, 'ports');

        return new JsonResponse(Ports::forMachine($node));
    }

    /** A new code for this node. It works once and for 15 minutes, and the one before it no longer does. */
    public static function newCode(Node $node): string
    {
        $code = Str::random(40);
        $until = now()->addMinutes(self::MINUTES);
        Cache::put(self::key($node), hash('sha256', $code), $until);
        Cache::put('node:code:'.hash('sha256', $code), $node->id, $until);
        // To show it again, for example after the page was closed. Without the key of the panel nobody can read it there.
        Cache::put(self::shown($node), Crypt::encryptString(json_encode([$code, $until->getTimestamp()], JSON_THROW_ON_ERROR)), $until);

        return $code;
    }

    /**
     * The code that is still good for this node.
     *
     * @return array{string, int}|null the code, and until when
     */
    public static function liveCode(Node $node): ?array
    {
        try {
            $kept = json_decode(Crypt::decryptString((string) Cache::get(self::shown($node))), true);
        } catch (DecryptException) {
            return null;
        }
        [$code, $until] = [$kept[0] ?? null, $kept[1] ?? null];
        $good = is_string($code) && is_int($until) && $until > now()->getTimestamp() && hash_equals((string) Cache::get(self::key($node)), hash('sha256', $code));

        return $good ? [$code, $until] : null;
    }

    public static function forgetCode(Node $node): void
    {
        Cache::forget(self::key($node));
        Cache::forget(self::shown($node));
    }

    /** The code works once, also when two machines come at the same moment. */
    private static function redeem(string $code): ?Node
    {
        return Cache::lock('node:pairing', 10)->block(5, function () use ($code): ?Node {
            $sum = hash('sha256', $code);
            // Redis gives numbers back as text.
            $id = Cache::pull("node:code:$sum");
            $node = is_numeric($id) ? Node::query()->find((int) $id) : null;
            if ($node === null || ! hash_equals((string) Cache::get(self::key($node)), $sum)) {
                return null;
            }
            self::forgetCode($node);

            return $node;
        });
    }

    private static function shown(Node $node): string
    {
        return 'node:code-shown:'.$node->id;
    }

    private static function key(Node $node): string
    {
        return 'node:code-of:'.$node->id;
    }

    private static function file(string $kind): string
    {
        return dirname(__DIR__)."/bin/byteprint-node-$kind";
    }
}
