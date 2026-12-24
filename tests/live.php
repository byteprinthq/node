<?php
// The class Node\Program against a real program on a real node. live.php <server uuid> <what> [json]
use Node\Program;
use Node\Trouble;
use Pterodactyl\Models\Server;

require '/app/vendor/autoload.php';
$app = require '/app/bootstrap/app.php';
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();
// "machine" is the same on the node of machine.sh; "own" is a folder of the tests beside the real servers, with 100 MB, so that nothing of others is touched.
$server = Server::query()->where('uuid', 'like', (in_array($argv[1], ['own', 'machine', 'gone', 'node']) ? '' : $argv[1]).'%')->firstOrFail();
if (in_array($argv[1], ['own', 'machine'])) {
    $server = $server->replicate()->forceFill(['uuid' => '0e570e57-0000-4000-8000-0e570e570e57', 'disk' => (int) (getenv('DISK') ?: 100)]);
}
// NODE=machine asks that node about a real server.
if ($argv[1] === 'machine' || getenv('NODE') === 'machine') {
    $server->setRelation('node', \Pterodactyl\Models\Node::query()->where('fqdn', 'machine')->firstOrFail());
}
// "gone" is a server whose folder does not exist, "node" asks about the whole node.
if ($argv[1] === 'gone') {
    $server = $server->replicate()->forceFill(['uuid' => '0e570e57-0000-4000-8000-00000000dead']);
}
// HIDDEN='*.key' plays an egg that hides these.
if (getenv('HIDDEN')) {
    $server->setRelation('egg', (new \Pterodactyl\Models\Egg)->forceFill(['file_denylist' => [getenv('HIDDEN')]]));
}
$program = ($argv[1] === 'node' ? Program::on($server->node) : Program::of($server))->lookAgain();
$with = json_decode($argv[3] ?? '[]', true, flags: JSON_THROW_ON_ERROR);
$show = fn (mixed $value): string => json_encode($value, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE)."\n";
$started = microtime(true);
try {
    $end = match ($argv[2]) {
        'info' => $program->info(),
        'can' => array_combine(\Node\Link::JOBS, array_map($program->whyNot(...), \Node\Link::JOBS)),
        'search' => (function () use ($program, $with, $show) { $hits = $program->search($with); foreach ($hits as $hit) { echo $show($hit); } return $hits->getReturn(); })(),
        default => $program->{$argv[2]}(...$with),
    };
    // A job is followed to its end.
    if (is_string($end) && strlen($end) === 32) {
        $last = '';
        do {
            usleep(200_000);
            // STOP=2 stops the job after two seconds.
            if (getenv('STOP') && microtime(true) - $started > (float) getenv('STOP')) {
                $program->stop($end);
            }
            $state = $program->job($end);
            if ($state['step'] !== $last) {
                echo '  ', $last = $state['step'], "\n";
            }
        } while ($state['ended'] === null);
        $end = $state;
    }
    echo $show($end);
} catch (Trouble $trouble) {
    echo $show(['trouble' => $trouble->reason, 'says' => $trouble->getMessage(), 'more' => $trouble->more, 'detail' => $trouble->detail]);
}
printf("%d ms\n", (microtime(true) - $started) * 1000);
