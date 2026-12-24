<?php

declare(strict_types=1);

namespace Node;

use Pterodactyl\Models\Server;

/** Knows what a door says while its server is off. Register the class with Program::answerDoorsWith(). */
interface AnswersDoors
{
    /**
     * Runs while somebody waits, two seconds for the list and four for a try to join: be quick.
     *
     * @param  'list'|'join'  $kind
     * @param  string|null  $name  who tries to join; unproven, anybody can write any name
     * @param  string|null  $address  where that comes from
     * @return array<string, mixed>|null text, about, refusal, icon as in setDoor(); null for what was stored there
     */
    public function answerDoor(Server $server, int $port, string $kind, ?string $name, ?string $address): ?array;
}
