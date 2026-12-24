<?php

declare(strict_types=1);

namespace Node;

use Illuminate\Bus\Queueable;
use Illuminate\Contracts\Queue\ShouldQueue;
use Illuminate\Foundation\Bus\Dispatchable;
use InvalidArgumentException;
use Pterodactyl\Models\Server;
use Pterodactyl\Models\User;
use Pterodactyl\Services\Extensions\ExtensionJobProgress;
use Throwable;

/** Looks after a job of the program: one short look every few seconds, so the queue stays free for others. */
final class Follow implements ShouldQueue
{
    use Dispatchable;
    use Queueable;

    public int $tries = 1;

    public int $timeout = 50;

    /** @param array<string, mixed> $with */
    private function __construct(
        private readonly string $server,
        private readonly string $job,
        private readonly string $extension,
        private readonly string $progress,
        private readonly ?string $then,
        private readonly array $with,
        private readonly int $since,
        private readonly int $silentSince = 0,
    ) {}

    /** @param array<string, mixed> $with */
    public static function begin(Server $server, string $job, string $extension, User $user, ?string $permission, ?string $then, array $with): string
    {
        if ($then !== null && ! is_subclass_of($then, WhenDone::class)) {
            throw new InvalidArgumentException("$then has to implement ".WhenDone::class.'.');
        }
        $progress = app(ExtensionJobProgress::class)->begin($extension, $user, $server, $permission)->id;
        dispatch(new self($server->uuid, $job, $extension, $progress, $then, $with, time()))->delay(1);

        return $progress;
    }

    public function handle(ExtensionJobProgress $progress): void
    {
        gc_collect_cycles(); // What the jobs before left lying. PHP itself waits with that until the worker is nearly full.
        $server = Server::query()->where('uuid', $this->server)->first();
        if (! $server instanceof Server) {
            return;
        }
        try {
            $state = Program::of($server)->job($this->job);
        } catch (Trouble $trouble) {
            if ($trouble->reason !== 'not_found' && ($this->silentSince === 0 || time() - $this->silentSince < 3600)) {
                $this->again($this->silentSince ?: time(), 15);

                return;
            }
            $state = ['id' => $this->job, 'status' => 'lost', 'ended' => time(), 'problem' => ['code' => $trouble->reason], 'result' => null];
        }

        $done = $state['status'] === 'done';
        $ended = $state['ended'] !== null;
        $this->show($progress, $state, $ended, $done);
        if (! $ended) {
            $this->again(0, time() - $this->since < 60 ? 2 : 5);

            return;
        }
        if ($this->then !== null) {
            app($this->then)->jobEnded($server, $state, $this->with);
        }
    }

    /** @param array<string, mixed> $state */
    private function show(ExtensionJobProgress $progress, array $state, bool $ended, bool $done): void
    {
        try {
            $before = $progress->find($this->extension, $this->progress);
            if ($before === null || $before->status !== 'running') {
                return;
            }
            $percent = ($state['total'] ?? 0) > 0 ? (int) min(99, floor($state['done'] * 100 / $state['total'])) : 0;
            $words = match (true) {
                $done => (string) trans('ext-node::trouble.done'),
                $ended && isset($state['problem']) => Trouble::from($state['problem'])->getMessage(),
                $ended => (string) trans('ext-node::trouble.'.$state['status']),
                default => (string) ($state['now'] ?: $state['step']),
            };
            $percent = max($percent, $before->percent);
            $progress->update($this->extension, $this->progress, $percent, mb_substr($words, 0, 900), $ended ? ($done ? 'completed' : 'failed') : 'running');
        } catch (Throwable $exception) {
            // Progress is for looking at. The job itself goes on without it.
            report($exception);
        }
    }

    private function again(int $silentSince, int $seconds): void
    {
        dispatch(new self($this->server, $this->job, $this->extension, $this->progress, $this->then, $this->with, $this->since, $silentSince))->delay($seconds);
    }
}
