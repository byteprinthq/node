<?php

declare(strict_types=1);

namespace Node;

use Pterodactyl\Models\Server;

/** Called once in the queue when a job that is followed has ended, however it ended. */
interface WhenDone
{
    /**
     * @param  array<string, mixed>  $state  as Program::job() returns it. `status` is done, failed, stopped, interrupted, or
     *                                       `lost` when the program could not be asked for an hour.
     * @param  array<string, mixed>  $with
     */
    public function jobEnded(Server $server, array $state, array $with): void;
}
