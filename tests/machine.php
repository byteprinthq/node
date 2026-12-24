<?php

// Makes a second node "Machine" for machine.sh and prints a code to pair it (up), takes it away again (down), or only lets the panel forget its key (cut).
use Illuminate\Support\Str;
use Pterodactyl\Models\Node;

require '/app/vendor/autoload.php';
(require '/app/bootstrap/app.php')->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();
$old = Node::query()->where('fqdn', 'machine')->first();
if (in_array($argv[1], ['down', 'cut'], true)) {
    if ($old) {
        (new \Node\Link($old))->cut();
    }
    if ($old && $argv[1] === 'down') {
        $old->allocations()->delete();
        $old->delete();
    }
    exit;
}
if (! $old) {
    $old = Node::query()->firstOrFail()->replicate()->forceFill(['uuid' => (string) Str::uuid(), 'name' => 'Machine', 'fqdn' => 'machine', 'daemon_token_id' => Str::random(16)]);
    $old->saveQuietly();
}
echo \Node\PairController::newCode($old);
