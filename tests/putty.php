<?php
// The login of an SFTP machine with a key of PuTTY that wants 1 GB to be opened. putty.php <fingerprint of the machine> [1: with signs before the key that nobody sees]
$lines = ['PuTTY-User-Key-File-3: ssh-ed25519', 'Encryption: aes256-cbc', 'Comment: x',
    'Public-Lines: 1', base64_encode("\0\0\0\x0bssh-ed25519\0\0\0\x20".str_repeat("\7", 32)),
    'Key-Derivation: Argon2id', 'Argon2-Memory: 1048576', 'Argon2-Passes: 13', 'Argon2-Parallelism: 1', 'Argon2-Salt: '.str_repeat('0a', 16),
    'Private-Lines: 1', base64_encode(str_repeat("\1", 48)), 'Private-MAC: '.str_repeat('00', 32)];
echo json_encode(['host' => 'far', 'user' => 'somebody', 'passphrase' => 'x', 'host_key' => $argv[1], 'key' => (isset($argv[2]) ? "\u{feff}\r\n \t" : '').implode("\n", $lines)."\n"], JSON_UNESCAPED_SLASHES);
