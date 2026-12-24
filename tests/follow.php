<?php

// A job of the program as another extension follows it: once in the real queue, once here with a class that is called at the end.
// php follow.php <uuid of a server, first letters>
use Pterodactyl\Models\Server;
use Pterodactyl\Models\User;
use Pterodactyl\Services\Extensions\ExtensionJobProgress;

require '/app/vendor/autoload.php';
(require '/app/bootstrap/app.php')->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();
final class Ended implements Node\WhenDone
{
    public function jobEnded(Server $server, array $state, array $with): void
    {
        echo 'called: ', $state['status'], ' ', json_encode($state['result']), ' ', json_encode($with), "\n";
    }
}
$server = Server::query()->where('uuid', 'like', $argv[1].'%')->firstOrFail();
$user = User::query()->where('root_admin', true)->firstOrFail();
$program = Node\Program::of($server);
$look = fn (string $id) => app(ExtensionJobProgress::class)->find('node', $id);
$id = $program->follow($program->scan(), 'node', $user);
for ($i = 0; $i < 30 && $look($id)->status === 'running'; $i++) {
    sleep(1);
}
echo 'queue: ', $look($id)->status, ' ', $look($id)->percent, ' ', $look($id)->message, "\n";
config(['queue.default' => 'sync']);
$id = $program->follow($program->scan(), 'node', $user, then: Ended::class, with: ['for' => 'a test']);
echo 'here: ', $look($id)->status, "\n";
