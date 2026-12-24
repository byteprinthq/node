<?php

// For ports.sh, about the node "Machine" of machine.php.   ports.php add <port>...   state   why   doors   door <to>   command
use Illuminate\Http\Request;
use Node\NodesController;
use Node\Program;
use Node\Trouble;
use Pterodactyl\Models\Allocation;
use Pterodactyl\Models\Node;
use Pterodactyl\Models\Server;

require '/app/vendor/autoload.php';
(require '/app/bootstrap/app.php')->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();
$node = Node::query()->where('fqdn', 'machine')->firstOrFail();
// A server on that machine: nothing is saved of it, the program only sees its uuid and one port.
$server = Server::query()->where('uuid', 'like', 'dac5%')->orWhere('name', 'Survival')->firstOrFail()->replicate()->forceFill(['uuid' => '0e570e57-0000-4000-8000-0e570e570e57', 'node_id' => $node->id]);
$server->setRelation('node', $node);
$answer = static function () use ($argv, $node, $server): mixed {
    return match ($argv[1]) {
        'add' => array_map(static fn (string $port) => Allocation::query()->forceCreate(['node_id' => $node->id, 'ip' => '127.0.0.1', 'port' => (int) $port])->id, array_slice($argv, 2)),
        'state' => (new NodesController)->show($node)->getData(),
        'why' => ['why' => Program::on($node)->lookAgain()->whyNot('motd')],
        'doors' => Program::of($server)->doors() + ['one' => Program::of($server)->freePort()],
        'command' => (new NodesController)->command(Request::create('/', 'POST', json_decode($argv[2], true)), $node)->getData(),
    };
};
try {
    echo json_encode($answer(), JSON_UNESCAPED_SLASHES);
} catch (Trouble $trouble) {
    echo json_encode(['trouble' => $trouble->reason, 'says' => $trouble->getMessage()], JSON_UNESCAPED_UNICODE);
}
