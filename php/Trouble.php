<?php

declare(strict_types=1);

namespace Node;

use Illuminate\Http\JsonResponse;
use RuntimeException;

/**
 * The program could not do it. `reason` is a short code (docs/for-extensions.md lists them), the message is a
 * sentence in the language of the person, ready to be shown.
 */
final class Trouble extends RuntimeException
{
    /** @param array<string, mixed> $more what is needed to go on, such as the fingerprint of an unknown machine */
    public function __construct(public readonly string $reason, public readonly array $more = [], public readonly string $detail = '')
    {
        $key = 'ext-node::trouble.'.$reason;
        $words = trans($key, ['detail' => $detail]);

        parent::__construct(is_string($words) && $words !== $key ? $words : (string) trans('ext-node::trouble.failed'));
    }

    /** @param array<string, mixed> $problem as the program sends it */
    public static function from(array $problem): self
    {
        // `why` is a finer code: `code` is the one panels older than it know.
        $code = $problem['more']['why'] ?? $problem['code'] ?? null;
        $code = is_string($code) ? $code : 'failed';

        return new self($code, is_array($problem['more'] ?? null) ? $problem['more'] : [], is_string($problem['text'] ?? null) ? mb_substr($problem['text'], 0, 300) : '');
    }

    /** An extension that does not catch this still answers with something people understand. */
    public function render(): JsonResponse
    {
        $status = match ($this->reason) {
            'not_found' => 404,
            'busy' => 429,
            'missing', 'silent', 'old', 'not_signed', 'inside', 'switched_off', 'not_there', 'no_ports' => 503,
            default => 422,
        };

        return new JsonResponse(['message' => $this->getMessage(), 'errors' => [['code' => 'node.'.$this->reason, 'status' => (string) $status, 'detail' => $this->getMessage(), 'meta' => $this->more]]], $status);
    }

    /** Expected, so not for the log of the panel. */
    public function report(): bool
    {
        return ! in_array($this->reason, ['inside', 'not_signed', 'question'], true);
    }
}
