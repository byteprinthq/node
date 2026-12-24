<?php

// Asks a port the way the server list of Minecraft does, or tries to join.   php ping.php <port> [join]
$number = function (int $n): string { $out = ''; do { $byte = $n & 127; $n >>= 7; $out .= chr($n ? $byte | 128 : $byte); } while ($n); return $out; };
$text = fn (string $value): string => $number(strlen($value)).$value;
$packet = fn (string $body): string => $number(strlen($body)).$body;
$join = ($argv[2] ?? '') === 'join';
$socket = @stream_socket_client("tcp://127.0.0.1:$argv[1]", $code, $why, 4) ?: exit("no connection: $why\n");
stream_set_timeout($socket, 4);
fwrite($socket, $packet("\0".$number(767).$text('play.example.test').pack('n', 25565).chr($join ? 2 : 1)));
fwrite($socket, $packet($join ? "\0".$text('Somebody').str_repeat("\1", 16) : "\0"));
$next = function () use ($socket): int { $n = $shift = 0; do { $byte = ord((string) fread($socket, 1)); $n |= ($byte & 127) << $shift; $shift += 7; } while ($byte & 128); return $n; };
$length = $next(); $kind = $next(); $size = $next(); $body = '';
while (strlen($body) < $size && ! feof($socket)) { $body .= fread($socket, $size - strlen($body)); }
echo "packet $kind: ", substr($body, 0, 400), "\n";
if (! $join && $body !== '') { fwrite($socket, $packet("\1".'12345678')); $next(); echo $next() === 1 && fread($socket, 8) === '12345678' ? "pong\n" : "no pong\n"; }
