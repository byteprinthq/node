<?php
// Tries to get past the signature of a real program. attack.php <server uuid>
use Node\Link;
use Node\Program;
use Node\Trouble;
use Pterodactyl\Models\Server;

require '/app/vendor/autoload.php';
$app = require '/app/bootstrap/app.php';
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();
$server = Server::query()->where('uuid', 'like', $argv[1].'%')->firstOrFail();
$other = Server::query()->where('id', '!=', $server->id)->firstOrFail();
$link = new Link($server->node);
$code = fn (string $bytes): string => rtrim(strtr(base64_encode($bytes), '+/', '-_'), '=');
$sign = function (array $change = [], ?string $key = null, string $head = '{"alg":"EdDSA","typ":"JWT"}', string $body = '{"folder":""}') use ($code, $link, $server): string {
    $claims = $change + ['aud' => $link->node->uuid, 'scope' => 'byteprint-node/1', 'iat' => time(), 'exp' => time() + 30, 'jti' => bin2hex(random_bytes(16)), 'act' => 'sizes', 'srv' => $server->uuid, 'sum' => $code(hash('sha256', $body, true))];
    $text = $code($head).'.'.$code(json_encode($claims));

    return $text.'.'.$code(sodium_crypto_sign_detached($text, $key ?? $link->secret()));
};
$send = function (?string $token, string $body = '{"folder":""}', string $action = 'sizes', string $method = 'POST') use ($link): string {
    $curl = curl_init($link->url().'/v1/'.$action);
    curl_setopt_array($curl, [CURLOPT_CUSTOMREQUEST => $method, CURLOPT_POSTFIELDS => $body, CURLOPT_HTTPHEADER => $token === null ? [] : ["Authorization: Bearer $token"], CURLOPT_RETURNTRANSFER => true, CURLOPT_SSL_VERIFYPEER => false, CURLOPT_SSL_VERIFYHOST => 0, CURLOPT_TIMEOUT => 10]);
    $text = (string) curl_exec($curl);

    return curl_getinfo($curl, CURLINFO_RESPONSE_CODE).' '.(json_decode($text, true)['problem']['code'] ?? 'fine');
};
$wrong = 0;
$see = function (string $name, string $want, string $got) use (&$wrong): void {
    $wrong += $want === $got ? 0 : 1;
    echo $want === $got ? 'ok    ' : 'WRONG ', $name, ': ', $got, "\n";
};
$no = '401 not_signed';
$once = $sign();
$see('a good one', '200 fine', $send($once));
$see('the same again', $no, $send($once));
$see('none', $no, $send(null));
$see('rubbish', $no, $send('a.b.c'));
$see('other words', $no, $send($sign(), '{"folder":"plugins"}'));
$see('another action', $no, $send($sign(), action: 'scan'));
$see('another node', $no, $send($sign(['aud' => $other->uuid])));
$see('another scope', $no, $send($sign(['scope' => 'byteprint-node/2'])));
$see('over', $no, $send($sign(['iat' => time() - 100, 'exp' => time() - 70])));
$see('too long', $no, $send($sign(['exp' => time() + 3600])));
$see('from tomorrow', $no, $send($sign(['iat' => time() + 600, 'exp' => time() + 630])));
$see('somebody else signs', $no, $send($sign(key: sodium_crypto_sign_secretkey(sodium_crypto_sign_keypair()))));
$see('alg none', $no, $send($sign(head: '{"alg":"none","typ":"JWT"}')));
$see('more in the head', $no, $send($sign(head: '{"alg":"EdDSA","typ":"JWT","jwk":{}}')));
$see('GET', $no, $send($sign(), method: 'GET'));
$see('a server that is not there', '404 not_found', $send($sign(['srv' => '00000000-0000-4000-8000-000000000000'])));
$see('a path as server', $no, $send($sign(['srv' => '../etc'])));
$see('no server', '422 question', $send($sign(['srv' => null])));
$up = '{"folder":"../'.$other->uuid.'"}';
$see('up and over', '422 path', $send($sign(body: $up), $up));

// Another key behind the address: nothing may be sent there.
$settings = (new Pterodactyl\Services\Extensions\ExtensionSettings('node'))->for($server->node);
$before = $settings->get('link');
$settings->set('link', ['pin' => base64_encode(random_bytes(32))] + $before);
try {
    Program::of($server)->sizes();
    $see('another key of the program', 'other_key', 'answered');
} catch (Trouble $trouble) {
    $see('another key of the program', 'other_key', $trouble->reason);
} finally {
    $settings->set('link', $before);
}
$see('and back', 'fine', Program::of($server)->lookAgain()->whyNot('sizes') ?? 'fine');
exit($wrong === 0 ? 0 : 1);
