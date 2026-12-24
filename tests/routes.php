<?php
// Asks every route as an administrator, as somebody else and as nobody, with good and with wrong input. Changes nothing for good.
// docker cp tests/routes.php byteprint-live1-panel-1:/tmp/node-routes.php && docker exec byteprint-live1-panel-1 php /tmp/node-routes.php
use Illuminate\Contracts\Http\Kernel;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Cache;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Str;
use Pterodactyl\Models\Node;
use Pterodactyl\Models\User;

require '/app/vendor/autoload.php';
$app = require '/app/bootstrap/app.php';
$kernel = $app->make(Kernel::class);
$kernel->bootstrap();
$app->bind(\Illuminate\Foundation\Http\Middleware\ValidateCsrfToken::class, fn () => new class { public function handle($r, $n) { return $n($r); } });
$app->bind(\Illuminate\Routing\Middleware\ThrottleRequests::class, fn () => new class { public function handle($r, $n) { return $n($r); } });

$ask = function (?User $user, string $method, string $path, array $body = []) use ($app, $kernel): array {
    $request = Request::create($path, $method, server: ['HTTP_ACCEPT' => 'application/json', 'CONTENT_TYPE' => 'application/json'], content: json_encode($body));
    $app->instance('request', $request);
    $app['auth']->forgetGuards();
    if ($user) {
        $app['auth']->guard('web')->setUser($user);
    }
    $answer = $kernel->handle($request);

    return [$answer->getStatusCode(), (string) $answer->getContent(), $answer];
};
[$asked, $wrong] = [0, 0];
$see = function (string $name, mixed $want, mixed $got) use (&$asked, &$wrong): void {
    $asked++;
    if ($want !== $got) {
        $wrong++;
        echo "WRONG $name: wanted ".json_encode($want).', got '.substr(json_encode($got), 0, 300)."\n";
    }
};

DB::beginTransaction();
$admin = User::query()->where('root_admin', true)->firstOrFail();
$person = User::query()->where('root_admin', false)->firstOrFail();
$node = Node::query()->firstOrFail()->replicate();
$node->forceFill(['uuid' => (string) Str::uuid(), 'name' => 'Only for a test', 'daemon_token_id' => Str::random(16)])->saveQuietly();
$base = '/api/admin/extensions/node';

$routes = [
    ['GET', $base, []], ['GET', "$base/$node->id", []], ['POST', "$base/$node->id/command", ['connect' => false, 'with' => []]],
    ['PATCH', "$base/$node->id", ['off' => []]], ['DELETE', "$base/$node->id", []],
];
foreach ($routes as [$method, $path, $body]) {
    $see("$method nobody", 401, $ask(null, $method, $path, $body)[0]);
    $see("$method person", 403, $ask($person, $method, $path, $body)[0]);
    $see("$method admin", $method === 'DELETE' ? 204 : 200, $ask($admin, $method, $path, $body)[0]);
}
$page = json_decode($ask($admin, 'GET', $base)[1], true);
$see('who uses it', true, is_array($page['users']) && ! in_array('Node', $page['users'], true));
$see('how to take it off', true, str_ends_with($page['remove'], 'install.sh\' | sudo sh -s -- --remove'));
$command = fn (array $more = []): array => json_decode($ask($admin, 'POST', "$base/$node->id/command", $more + ['connect' => true, 'with' => []])[1], true);
$code = fn (array $answer): string => preg_match('~pairing_code=(\w{40})~', $answer['command'], $found) ? $found[1] : 'none';
[$first, $again, $other] = [$command(), $command(), $command(['with' => ['restic'], 'from' => '203.0.113.7'])];
$see('the same code when the window is opened again', $code($first), $code($again));
$see('and with other choices', $code($first), $code($other));
$see('it says how long', true, $first['left'] > 890 && $first['left'] <= 900);
$see('nobody can read it in the cache', false, str_contains((string) Cache::get("node:code-shown:$node->id"), $code($first)));
$new = $command(['new' => true]);
$see('a new one when asked for', false, $code($new) === $code($first));
$pair = fn (string $code): int => $ask(null, 'POST', '/extensions/node/pair', ['code' => $code, 'pin' => str_repeat('A', 43).'=', 'port' => 8446, 'version' => '1.1.0', 'arch' => 'x86_64'])[0];
$see('the one before it is worth nothing', 403, $pair($code($first)));
$see('the new one works once', [200, 403], [$pair($code($new)), $pair($code($new))]);
$see('and is not offered again', false, $code($command()) === $code($new));
Illuminate\Support\Carbon::setTestNow(now()->addMinutes(16));
$see('one that has run out is not offered again', true, ($late = $command())["left"] > 890);
Illuminate\Support\Carbon::setTestNow();
(new \Node\Link($node))->cut();
$speaks = (clone $admin)->forceFill(['language' => 'ar']);
$see('a problem in the language of the person', trans('ext-node::trouble.missing', [], 'ar'), json_decode($ask($speaks, 'DELETE', "$base/$node->id/away")[1], true)['message'] ?? null);
$see('another node', 404, $ask($admin, 'GET', "$base/999999")[0]);
$see('missing', 'missing', json_decode($ask($admin, 'GET', "$base/$node->id")[1], true)['state'] ?? null);
foreach ([['off' => ['rm']], ['off' => 'scan'], ['off' => ['scan', 'scan']], []] as $body) {
    $see('off '.json_encode($body), 422, $ask($admin, 'PATCH', "$base/$node->id", $body)[0]);
}
foreach ([['connect' => true, 'with' => ['restic; rm -rf /']], ['connect' => 'x', 'with' => []], ['connect' => true, 'with' => [], 'from' => '1.2.3.4; id'], ['connect' => true, 'with' => [], 'from' => '1.2.3.4/33'], ['with' => []], ['connect' => true]] as $body) {
    $see('command '.json_encode($body), 422, $ask($admin, 'POST', "$base/$node->id/command", $body)[0]);
}

// The way a machine goes. A new code ends the one before it.
$before = json_decode($ask($admin, 'POST', "$base/$node->id/command", ['connect' => true, 'with' => []])[1], true)['command'];
preg_match('~pairing_code=(\w{40})~', $before, $older);
$command = json_decode($ask($admin, 'POST', "$base/$node->id/command", ['connect' => true, 'new' => true, 'with' => ['restic', 'caddy'], 'from' => '203.0.113.7, 2001:db8::/32'])[1], true)['command'];
$see('command', 1, preg_match("~^\\(echo pairing_code=([A-Za-z0-9]{40}); curl -fsSL 'https?://[^']+/extensions/node/install\\.sh'\\) \\| sudo sh -s -- --with restic,caddy --only-from 203\\.0\\.113\\.7,2001:db8::/32( --plain-http)?$~", $command, $found));
// Over plain http only after an extra yes, and then the command says it.
$http = str_starts_with((string) config('app.url'), 'http://');
$plain = json_decode($ask($admin, 'POST', "$base/$node->id/command", ['connect' => false, 'with' => [], 'plain' => true])[1], true)['command'] ?? '';
$see('command with a yes to http', $http, str_contains($plain, '--plain-http'));
$plain = json_decode($ask($admin, 'POST', "$base/$node->id/command", ['connect' => false, 'with' => []])[1], true)['command'] ?? '';
$see('command without that yes', false, str_contains($plain, '--plain-http'));
[$status, $sums] = $ask(null, 'GET', '/extensions/node/program/SHA256SUMS');
$see('the list of a release', 200, $status);
$see('no signature without a key', 404, $ask(null, 'GET', '/extensions/node/program/SHA256SUMS.sig')[0]);
$see('no other file', 404, $ask(null, 'GET', '/extensions/node/program/SHA256SUMS.key')[0]);
$hello = ['code' => $found[1] ?? '', 'pin' => base64_encode(random_bytes(32)), 'port' => 8446, 'version' => '1.0.0', 'arch' => 'x86_64'];
foreach (['code' => str_repeat('a', 39), 'pin' => 'short', 'port' => 70000, 'version' => '1.0.0; id', 'arch' => 'mips'] as $field => $bad) {
    $see("pair with a wrong $field", 422, $ask(null, 'POST', '/extensions/node/pair', [$field => $bad] + $hello)[0]);
}
$see('pair with another code', 403, $ask(null, 'POST', '/extensions/node/pair', ['code' => Str::random(40)] + $hello)[0]);
$plain = Request::create('/extensions/node/pair', 'POST', server: ['CONTENT_TYPE' => 'application/json'], content: json_encode(['code' => Str::random(40)] + $hello));
$app->instance('request', $plain);
$see('why, in words, for the installer', true, str_contains((string) (json_decode((string) $kernel->handle($plain)->getContent(), true)['message'] ?? ''), 'Copy a new command'));
$see('pair with the code before', 403, $ask(null, 'POST', '/extensions/node/pair', ['code' => $older[1] ?? ''] + $hello)[0]);
[$status, $text] = $ask(null, 'POST', '/extensions/node/pair', $hello);
$welcome = json_decode($text, true);
$see('pair', [200, $node->uuid, 32], [$status, $welcome['node'] ?? null, strlen(base64_decode($welcome['panel_key'] ?? ''))]);
$see('ports of the node', true, is_array($welcome['server_ports'] ?? null));
$see('the same code again', 403, $ask(null, 'POST', '/extensions/node/pair', $hello)[0]);
$about = (new \Node\Link($node))->about();
$see('kept', [$hello['pin'], 8446], [$about['pin'], $about['port']]);
$stored = json_encode(DB::table('settings')->get()).json_encode($ask($admin, 'GET', $base)[1]).json_encode($ask($admin, 'GET', "$base/$node->id")[1]);
$see('the signing key is nowhere readable', false, str_contains($stored, substr(json_encode(base64_encode((new \Node\Link($node))->secret())), 1, 40)));
// Where the node itself has a program, that one has another key.
$see('no answer, or not from this one', true, in_array(json_decode($ask($admin, 'GET', "$base/$node->id")[1], true)['state'] ?? null, ['silent', 'refused'], true));
$see('cut', 204, $ask($admin, 'DELETE', "$base/$node->id")[0]);
$see('cut is gone', false, (new \Node\Link($node))->isMade());

// What machines fetch.
[$status, $script, $answer] = $ask(null, 'GET', '/extensions/node/install.sh');
$see('script', [200, 'text/plain; charset=utf-8', false], [$status, strtolower((string) $answer->headers->get('Content-Type')), str_contains($script, '@SUM_') || str_contains($script, '@PANEL@')]);
$see('script sets no cookie', [], $answer->headers->getCookies());
$see('program', 200, $ask(null, 'GET', '/extensions/node/program/x86_64')[0]);
$see('a way out of the folder', false, str_contains($ask(null, 'GET', '/extensions/node/program/..%2Fextension.json')[1], 'NodeProvider'));
foreach (['mips', 'x86_64.bak'] as $kind) {
    $see("program $kind", 404, $ask(null, 'GET', "/extensions/node/program/$kind")[0]);
}
// What a paired program asks: what a door says now.
$pair = openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => 'secp384r1']);
$other = openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => 'secp384r1']);
$public = fn ($key): string => (string) base64_decode(preg_replace('/-----[^-]+-----|\s/', '', openssl_pkey_get_details($key)['key']));
(new \Node\Link($node))->make(base64_encode(hash('sha256', $public($pair), true)), 8446, '1.0.0', 'x86_64');
$place = \Pterodactyl\Models\Allocation::query()->forceCreate(['node_id' => $node->id, 'ip' => '127.0.0.1', 'port' => 25999]);
$server = \Pterodactyl\Models\Server::query()->firstOrFail()->replicate();
$server->forceFill(['uuid' => (string) Str::uuid(), 'uuidShort' => Str::random(8), 'node_id' => $node->id, 'allocation_id' => $place->id, 'external_id' => null])->saveQuietly();
final class TestDoor implements \Node\AnswersDoors
{
    public function answerDoor(\Pterodactyl\Models\Server $server, int $port, string $kind, ?string $name, ?string $address): ?array
    {
        return $kind === 'list' ? null : ['text' => "$server->uuid $port $name $address"];
    }
}
$door = function (array $change = [], $signer = null, $shown = null, string $after = '') use ($ask, $node, $server, $pair, $public): array {
    $question = json_encode($change + ['for' => 'door', 'node' => $node->uuid, 'time' => time(), 'once' => bin2hex(random_bytes(16)), 'server' => $server->uuid, 'port' => 25700, 'kind' => 'join', 'name' => 'Alice', 'address' => '10.0.0.1']);
    openssl_sign($question, $signature, $signer ?? $pair, OPENSSL_ALGO_SHA384);

    return $ask(null, 'POST', '/extensions/node/door', ['question' => base64_encode($question.$after), 'key' => base64_encode($public($shown ?? $pair)), 'signature' => base64_encode($signature)]);
};
$ports = function (array $change = [], $signer = null) use ($ask, $node, $pair, $public): array {
    $question = json_encode($change + ['for' => 'ports', 'node' => $node->uuid, 'time' => time(), 'once' => bin2hex(random_bytes(16))]);
    openssl_sign($question, $signature, $signer ?? $pair, OPENSSL_ALGO_SHA384);

    return $ask(null, 'POST', '/extensions/node/ports', ['question' => base64_encode($question), 'key' => base64_encode($public($pair)), 'signature' => base64_encode($signature)]);
};
$see('ports', [200, true, true], [($got = $ports())[0], is_array(($told = json_decode($got[1], true))['server_ports'] ?? null), in_array($node->daemonListen, $told['kept_ports'] ?? [], true)]);
$see('ports, a question for a door', 403, $ports(['for' => 'door'])[0]);
$see('door, a question for ports', 403, $door(['for' => 'ports'])[0]);
$see('ports, another key', 403, $ports([], $other)[0]);
$see('ports, old', 403, $ports(['time' => time() - 120])[0]);
$see('ports, twice', [200, 403], [$ports(['once' => $once = bin2hex(random_bytes(16))])[0], $ports(['once' => $once])[0]]);
$see('ports, nothing', 422, $ask(null, 'POST', '/extensions/node/ports')[0]);
$see('door, nobody answers', [200, '{"answer":null}'], array_slice($door(), 0, 2));
\Node\Program::answerDoorsWith(TestDoor::class);
$see('door, join', [200, ['answer' => ['text' => "$server->uuid 25700 Alice 10.0.0.1"]]], [($got = $door())[0], json_decode($got[1], true)]);
$see('door, list', [200, '{"answer":null}'], array_slice($door(['kind' => 'list']), 0, 2));
$see('door, another key', 403, $door([], $other, $other)[0]);
$see('door, another key under the right one', 403, $door([], $other)[0]);
$see('door, changed', 403, $door(after: ' ')[0]);
$see('door, old', 403, $door(['time' => time() - 120])[0]);
$see('door, for something else', 403, $door(['for' => 'pair'])[0]);
$see('door, another node', 403, $door(['node' => Node::query()->where('id', '!=', $node->id)->firstOrFail()->uuid])[0]);
$see('door, server of another node', 404, $door(['server' => \Pterodactyl\Models\Server::query()->where('node_id', '!=', $node->id)->firstOrFail()->uuid])[0]);
$see('door, twice', [200, 403], [$door(['once' => $once = bin2hex(random_bytes(16))])[0], $door(['once' => $once])[0]]);
$see('door, nothing', 422, $ask(null, 'POST', '/extensions/node/door')[0]);
$see('door, rubbish', 403, $ask(null, 'POST', '/extensions/node/door', ['question' => 'e30=', 'key' => 'a', 'signature' => 'b'])[0]);
DB::rollBack();
echo $wrong === 0 ? "all $asked as wanted\n" : "$wrong of $asked wrong\n";
exit($wrong === 0 ? 0 : 1);
