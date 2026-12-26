<?php

declare(strict_types=1);

namespace Node;

use Pterodactyl\Models\Node;
use Pterodactyl\Services\Extensions\ExtensionSettings;

/** What the panel knows of the program on one node. The signing key never leaves the panel. */
final class Link
{
    public const array JOBS = ['search', 'sizes', 'fetch', 'backup', 'proxy', 'motd', 'scan', 'read', 'join'];

    private readonly ExtensionSettings $settings;

    public function __construct(public readonly Node $node)
    {
        $this->settings = (new ExtensionSettings('node'))->for($node);
    }

    public function isMade(): bool
    {
        return is_string($this->settings->get('key')) && is_array($this->settings->get('link'));
    }

    /** @return array{pin: string, port: int, version: string, arch: string, since: string} */
    public function about(): array
    {
        return $this->settings->get('link') ?? throw new Trouble('missing');
    }

    public function secret(): string
    {
        $key = $this->settings->get('key');

        return is_string($key) ? (string) base64_decode($key, true) : throw new Trouble('missing');
    }

    public function url(): string
    {
        $host = $this->node->fqdn;

        return sprintf('https://%s:%d', str_contains($host, ':') && ! str_starts_with($host, '[') ? "[$host]" : $host, $this->about()['port']);
    }

    /** A new pair of keys. The public half goes to the program. */
    public function make(string $pin, int $port, string $version, string $arch): string
    {
        $pair = sodium_crypto_sign_keypair();
        $this->settings->setManySecrets([
            'link' => ['pin' => $pin, 'port' => $port, 'version' => $version, 'arch' => $arch, 'since' => now()->toIso8601String()],
            'key' => base64_encode(sodium_crypto_sign_secretkey($pair)),
        ], ['key']);

        return base64_encode(sodium_crypto_sign_publickey($pair));
    }

    public function cut(): void
    {
        foreach (['key', 'link'] as $key) {
            $this->settings->forget($key);
        }
    }

    /** @return list<string> jobs the administrator switched off for this node */
    public function off(): array
    {
        $off = $this->settings->get('off', []);

        return is_array($off) ? array_values(array_intersect(self::JOBS, $off)) : [];
    }

    /** @param list<string> $jobs */
    public function switchOff(array $jobs): void
    {
        $this->settings->set('off', array_values(array_intersect(self::JOBS, $jobs)));
    }
}
