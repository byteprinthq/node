<?php
// A far way to another machine: everything the caller says arrives this many seconds later. slow.php <own port> <host> <port> <seconds>
$door = stream_socket_server("tcp://0.0.0.0:$argv[1]") ?: exit(1);
[$pairs, $later] = [[], []];
while (true) {
    $read = [$door];
    foreach ($pairs as $id => [$near, $far]) {
        $read[] = $id === (int) $near ? $near : $far;
    }
    $none = null;
    stream_select($read, $none, $none, 0, 50_000);
    foreach ($read as $stream) {
        if ($stream === $door) {
            $near = stream_socket_accept($door);
            $far = stream_socket_client("tcp://$argv[2]:$argv[3]");
            $pairs[(int) $near] = $pairs[(int) $far] = [$near, $far];
            continue;
        }
        [$near, $far] = $pairs[(int) $stream] ?? [null, null];
        if ($near === null) {
            continue;
        }
        $bytes = fread($stream, 65536);
        $later[] = [microtime(true) + ($stream === $near ? (float) $argv[4] : 0), $stream === $near ? $far : $near, (string) $bytes];
        if ($bytes === '' || $bytes === false) {
            unset($pairs[(int) $near], $pairs[(int) $far]);
        }
    }
    foreach ($later as $key => [$when, $to, $bytes]) {
        if ($when <= microtime(true)) {
            $bytes === '' ? @stream_socket_shutdown($to, STREAM_SHUT_WR) : @fwrite($to, $bytes);
            unset($later[$key]);
        }
    }
}
