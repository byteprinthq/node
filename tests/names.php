<?php

// A name server that says "far", then 127.0.0.1, then "far" … for swap.test, and passes everything else on. Beside it something
// that listens on 127.0.0.1:22 and writes down who came.   names.php <address of far>
$far = $argv[1];
$names = stream_socket_server('udp://127.0.0.1:53', $code, $why, STREAM_SERVER_BIND) ?: exit($why);
$inside = stream_socket_server('tcp://127.0.0.1:22', $code, $why) ?: exit($why);
$asked = 0;
while (true) {
    $ready = [$names, $inside];
    $none = null;
    stream_select($ready, $none, $none, null);
    if (in_array($inside, $ready, true)) {
        $who = stream_socket_accept($inside);
        file_put_contents('/tmp/names-hits', "HIT INSIDE\n", FILE_APPEND);
        fclose($who);
    }
    if (! in_array($names, $ready, true)) {
        continue;
    }
    $question = stream_socket_recvfrom($names, 1500, 0, $from);
    if (! str_contains($question, "\4swap\4test\0")) {
        $next = stream_socket_client('udp://127.0.0.11:53', $code, $why, 2);
        stream_set_timeout($next, 2);
        fwrite($next, $question);
        stream_socket_sendto($names, (string) fread($next, 1500), 0, $from);

        continue;
    }
    $end = strpos($question, "\4test\0") + 6;
    $kind = unpack('n', $question, $end)[1];
    $body = substr($question, 12, $end + 4 - 12);
    $answer = '';
    if ($kind === 1) {
        $address = $asked++ % 2 === 0 ? $far : '127.0.0.1';
        file_put_contents('/tmp/names-hits', "said $address\n", FILE_APPEND);
        $answer = "\xc0\x0c".pack('nnNn', 1, 1, 0, 4).inet_pton($address);
    }
    stream_socket_sendto($names, substr($question, 0, 2)."\x81\x80".pack('nnnn', 1, $answer === '' ? 0 : 1, 0, 0).$body.$answer, 0, $from);
}
