<?php
// Another machine that means harm, for greedy.sh. trap.php names|silence <port>
$door = stream_socket_server("tcp://0.0.0.0:$argv[2]") ?: exit(1);
$all = [];
while (true) {
    $stream = @stream_socket_accept($door, 600);
    if (! $stream) {
        continue;
    }
    $all[] = $stream;
    if ($argv[1] === 'silence') {
        continue;
    }
    // FTP as far as the program needs it, and then a listing without end.
    fwrite($stream, "220 welcome\r\n");
    $data = stream_socket_server('tcp://0.0.0.0:0');
    $port = (int) substr(strrchr(stream_socket_get_name($data, false), ':'), 1);
    while (($line = fgets($stream)) !== false) {
        $word = strtoupper(trim(explode(' ', $line)[0]));
        fwrite($stream, match ($word) {
            'USER' => "331 and the password?\r\n",
            'PASS' => "230 come in\r\n",
            'FEAT' => "211-this\r\n MLST type*;size*;modify*;\r\n211 end\r\n",
            'EPSV' => "229 there (|||$port|)\r\n",
            'PASV' => sprintf("227 there (127,0,0,1,%d,%d)\r\n", $port >> 8, $port & 255),
            'MLSD', 'LIST' => "150 here it comes\r\n",
            default => "200 fine\r\n",
        });
        if ($word === 'MLSD' || $word === 'LIST') {
            $out = stream_socket_accept($data, 10);
            for ($n = 0; $out && ! feof($out); $n += 1000) {
                $text = '';
                for ($m = $n; $m < $n + 1000; $m++) {
                    $text .= "type=file;size=1;modify=20200101000000; $m".str_repeat('a', 200).".txt\r\n";
                }
                if (@fwrite($out, $text) === false) {
                    break;
                }
            }
            break;
        }
    }
}
