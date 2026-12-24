<?php

declare(strict_types=1);

namespace Node;

use Closure;
use Illuminate\Contracts\Validation\ValidationRule;

/** Addresses or networks with commas in between, and nothing else: they become part of a command. */
final class Addresses implements ValidationRule
{
    public function validate(string $attribute, mixed $value, Closure $fail): void
    {
        foreach (explode(',', is_string($value) ? $value : '') as $one) {
            [$address, $length] = [...explode('/', trim($one), 2), null];
            $most = filter_var($address, FILTER_VALIDATE_IP, FILTER_FLAG_IPV4) === false ? 128 : 32;
            if (filter_var($address, FILTER_VALIDATE_IP) === false || ($length !== null && (! ctype_digit($length) || (int) $length > $most))) {
                $fail('ext-node::trouble.addresses')->translate();

                return;
            }
        }
    }
}
