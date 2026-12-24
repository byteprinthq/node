<?php
// A crowd that connects and says nothing, from the same address as the panel, must not shut the panel out. crowd.php <server uuid>
use Node\Link;
use Node\Program;
use Pterodactyl\Models\Server;

require '/app/vendor/autoload.php';
$app = require '/app/bootstrap/app.php';
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();
$server = Server::query()->where('uuid', 'like', $argv[1].'%')->firstOrFail();
$at = parse_url((new Link($server->node))->url());
$crowd = [];
$wrong = 0;
foreach (range(1, 10) as $round) {
    // More and more of them, and half have started to speak TLS.
    foreach (range(1, 60) as $n) {
        $stream = @stream_socket_client("tcp://$at[host]:$at[port]", $code, $text, 1);
        if ($stream) {
            $n % 2 || @fwrite($stream, "\x16\x03\x01\x02\x00\x01\x00");
            $crowd[] = $stream;
        }
    }
    $started = microtime(true);
    try {
        Program::of($server)->sizes();
        $says = 'answered';
    } catch (Throwable $trouble) {
        $says = 'WRONG '.$trouble->getMessage();
        $wrong++;
    }
    printf("%d connected so far: %s after %d ms\n", count($crowd), $says, (microtime(true) - $started) * 1000);
}
sleep(6);
$open = count(array_filter($crowd, function ($stream): bool {
    stream_set_blocking($stream, false);
    @fread($stream, 100);

    return ! feof($stream);
}));
echo "$open of them still open after 6 seconds\n";
exit($wrong + $open === 0 ? 0 : 1);
