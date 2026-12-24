# Work of others

Byteprint Node is under the MIT licence (see LICENSE). This file names what it carries or uses from others. `tests/licences.sh` writes it; do not change it by hand.
The program holds the same text: `byteprint-node licences`.

## Programs beside it

They are not part of this extension. The installer fetches the first two from their makers only when the owner ticks them, and does not install a file with another sum.

| program | licence | from | checked by |
|---|---|---|---|
| restic 0.18.1 | BSD-2-Clause | <https://github.com/restic/restic/releases/tag/v0.18.1> | SHA-256 x86_64 `680838f19d67151adba227e1570cdd8af12c19cf1735783ed1ba928bc41f363d`, arm64 `87f53fddde38764095e9c058a3b31834052c37e5826d2acf34e18923c006bd45` |
| Caddy 2.11.7 | Apache-2.0 | <https://github.com/caddyserver/caddy/releases/tag/v2.11.7> | SHA-512 x86_64 `a7a433a1b133efc3c8d10eb0b99d52a24b5ef5c322dc77f5282182b1c0402139ab83f3a99f0c52409df77d20123fb0b523edad8a66d8f5e49136197bf61ef0e7`, arm64 `3db36ba90c7a6e8dda40ee3dd71fa08844c76b5fb08f61b31e5e78d2ed38e71c51dc7baed875e50d1ca1279196e84302967237386ae87c91ae9f2aaceada682e` |
| ClamAV | GPL-2.0 | not fetched and not shipped | nothing to check: if the owner has installed it, the program talks to it over its socket |
| git | GPL-2.0 | not fetched by the installer and not shipped | nothing to check: if it is on the machine, the program starts it as a program of its own |

`daemon/Dockerfile` is a recipe: whoever builds the image takes restic from `restic/restic:0.18.1`, and git from Alpine. Whoever passes such an image on passes these programs on, too, with the
duties of their licences.

## In the browser

| part | version | licence |
|---|---|---|
| lucide-react | 1.95.0 | ISC, and MIT for the icons from Feather |
| tailwindcss | 4.3.5 | MIT |

## In the program

Built with Rust 1.89. Its standard library (MIT OR Apache-2.0) and the crates in it, LLVM's libunwind and start files (Apache-2.0 WITH LLVM-exception, which asks for nothing in a finished program)
and musl (MIT) are linked in; in the arm64 one also the runtime of Zig 0.14.1 (MIT).

207 crates. Where a crate offers a choice, the fourth column is what we take. None of them asks a program that uses it to be under its own licence.

| crate | version | licence | taken | from |
|---|---|---|---|---|
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 | MIT | <https://github.com/oyvindln/adler2> |
| aead | 0.6.1 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/traits> |
| aes | 0.9.4 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/block-ciphers> |
| aes-gcm | 0.11.1 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/AEADs> |
| aho-corasick | 1.1.5 | Unlicense OR MIT | MIT | <https://github.com/BurntSushi/aho-corasick> |
| asn1-rs | 0.7.2 | MIT OR Apache-2.0 | MIT | <https://github.com/rusticata/asn1-rs.git> |
| atomic-waker | 1.1.2 | Apache-2.0 OR MIT | MIT | <https://github.com/smol-rs/atomic-waker> |
| base16ct | 1.0.0 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/formats> |
| base64 | 0.22.1 | MIT OR Apache-2.0 | MIT | <https://github.com/marshallpierce/rust-base64> |
| base64 | 0.23.1 | MIT OR Apache-2.0 | MIT | <https://github.com/marshallpierce/rust-base64> |
| base64ct | 1.8.3 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/formats> |
| bcrypt-pbkdf | 0.11.0 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/password-hashes> |
| bit-vec | 0.9.1 | Apache-2.0 OR MIT | MIT | <https://github.com/contain-rs/bit-vec> |
| bitflags | 2.13.2 | MIT OR Apache-2.0 | MIT | <https://github.com/bitflags/bitflags> |
| block-buffer | 0.12.3 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/utils> |
| block-padding | 0.4.2 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/utils> |
| blowfish | 0.10.0 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/block-ciphers> |
| bstr | 1.14.0 | MIT OR Apache-2.0 | MIT | <https://github.com/BurntSushi/bstr> |
| byteorder | 1.5.1 | Unlicense OR MIT | MIT | <https://github.com/BurntSushi/byteorder> |
| bytes | 1.12.2 | MIT | MIT | <https://github.com/tokio-rs/bytes> |
| cbc | 0.2.1 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/block-modes> |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-lang/cfg-if> |
| chacha20 | 0.10.2 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/stream-ciphers> |
| cipher | 0.5.3 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/traits> |
| cmov | 0.5.4 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/utils> |
| const-oid | 0.10.3 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/formats> |
| constant_time_eq | 0.6.2 | CC0-1.0 OR MIT-0 OR Apache-2.0 | MIT-0 | <https://codeberg.org/cesarb/constant_time_eq> |
| core_detect | 1.0.0 | MIT OR Apache-2.0 | MIT | <https://github.com/thomcc/core_detect> |
| cpubits | 0.1.1 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/utils> |
| cpufeatures | 0.3.2 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/utils> |
| crc32fast | 1.5.6 | MIT OR Apache-2.0 | MIT | <https://github.com/srijs/rust-crc32fast> |
| crossbeam-deque | 0.8.8 | MIT OR Apache-2.0 | MIT | <https://github.com/crossbeam-rs/crossbeam> |
| crossbeam-epoch | 0.9.21 | MIT OR Apache-2.0 | MIT | <https://github.com/crossbeam-rs/crossbeam> |
| crossbeam-utils | 0.8.23 | MIT OR Apache-2.0 | MIT | <https://github.com/crossbeam-rs/crossbeam> |
| crypto-bigint | 0.7.12 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/crypto-bigint> |
| crypto-common | 0.2.2 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/traits> |
| crypto-primes | 0.7.2 | Apache-2.0 OR MIT | MIT | <https://github.com/entropyxyz/crypto-primes> |
| ctr | 0.10.1 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/block-modes> |
| ctutils | 0.4.9 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/utils> |
| curve25519-dalek | 5.1.0 | BSD-3-Clause | BSD-3-Clause | <https://github.com/dalek-cryptography/curve25519-dalek/tree/main/curve25519-dalek> |
| dashmap | 6.2.1 | MIT | MIT | <https://github.com/xacrimon/dashmap> |
| data-encoding | 2.11.1 | MIT | MIT | <https://github.com/ia0/data-encoding> |
| der | 0.8.3 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/formats> |
| der-parser | 10.0.0 | MIT OR Apache-2.0 | MIT | <https://github.com/rusticata/der-parser.git> |
| deranged | 0.5.9 | MIT OR Apache-2.0 | MIT | <https://github.com/jhpratt/deranged> |
| des | 0.9.0 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/block-ciphers> |
| digest | 0.11.3 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/traits> |
| ecdsa | 0.17.1 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/signatures> |
| ed25519 | 3.0.0 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/signatures> |
| ed25519-dalek | 3.0.0 | BSD-3-Clause | BSD-3-Clause | <https://github.com/dalek-cryptography/curve25519-dalek/tree/main/ed25519-dalek> |
| elliptic-curve | 0.14.3 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/traits> |
| encoding_rs_io | 0.1.8 | MIT OR Apache-2.0 | MIT | <https://github.com/BurntSushi/encoding_rs_io> |
| encoding_rs | 0.8.44 | (Apache-2.0 OR MIT) AND BSD-3-Clause | MIT, BSD-3-Clause | <https://github.com/hsivonen/encoding_rs> |
| enumflags2 | 0.7.12 | MIT OR Apache-2.0 | MIT | <https://github.com/meithecatte/enumflags2> |
| equivalent | 1.0.3 | Apache-2.0 OR MIT | MIT | <https://github.com/indexmap-rs/equivalent> |
| errno | 0.3.15 | MIT OR Apache-2.0 | MIT | <https://github.com/lambda-fairy/rust-errno> |
| ff | 0.14.0 | MIT OR Apache-2.0 | MIT | <https://github.com/zkcrypto/ff> |
| filetime | 0.2.30 | MIT OR Apache-2.0 | MIT | <https://github.com/alexcrichton/filetime> |
| flate2 | 1.1.11 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-lang/flate2-rs> |
| futures | 0.3.34 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-lang/futures-rs> |
| futures-channel | 0.3.34 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-lang/futures-rs> |
| futures-core | 0.3.34 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-lang/futures-rs> |
| futures-executor | 0.3.34 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-lang/futures-rs> |
| futures-io | 0.3.34 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-lang/futures-rs> |
| futures-sink | 0.3.34 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-lang/futures-rs> |
| futures-task | 0.3.34 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-lang/futures-rs> |
| futures-util | 0.3.34 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-lang/futures-rs> |
| getrandom | 0.2.17 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-random/getrandom> |
| getrandom | 0.4.4 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-random/getrandom> |
| ghash | 0.6.0 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/universal-hashes> |
| globset | 0.4.22 | Unlicense OR MIT | MIT | <https://github.com/BurntSushi/ripgrep/tree/master/crates/globset> |
| grep-matcher | 0.1.9 | Unlicense OR MIT | MIT | <https://github.com/BurntSushi/ripgrep/tree/master/crates/matcher> |
| grep-regex | 0.1.14 | Unlicense OR MIT | MIT | <https://github.com/BurntSushi/ripgrep/tree/master/crates/regex> |
| grep-searcher | 0.1.17 | Unlicense OR MIT | MIT | <https://github.com/BurntSushi/ripgrep/tree/master/crates/searcher> |
| group | 0.14.0 | MIT OR Apache-2.0 | MIT | <https://github.com/zkcrypto/group> |
| hashbrown | 0.14.5 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-lang/hashbrown> |
| hashbrown | 0.17.2 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-lang/hashbrown> |
| hex-literal | 1.1.0 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/utils> |
| hkdf | 0.13.0 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/KDFs/> |
| hmac | 0.13.0 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/MACs> |
| http | 1.6.0 | MIT OR Apache-2.0 | MIT | <https://github.com/hyperium/http> |
| http-body | 1.1.0 | MIT | MIT | <https://github.com/hyperium/http-body> |
| http-body-util | 0.1.5 | MIT | MIT | <https://github.com/hyperium/http-body> |
| httparse | 1.10.1 | MIT OR Apache-2.0 | MIT | <https://github.com/seanmonstar/httparse> |
| httpdate | 1.0.4 | MIT OR Apache-2.0 | MIT | <https://github.com/pyfisch/httpdate> |
| hybrid-array | 0.4.16 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/hybrid-array> |
| hyper | 1.13.1 | MIT | MIT | <https://github.com/hyperium/hyper> |
| hyper-util | 0.1.22 | MIT | MIT | <https://github.com/hyperium/hyper-util> |
| ignore | 0.4.35 | Unlicense OR MIT | MIT | <https://github.com/BurntSushi/ripgrep/tree/master/crates/ignore> |
| indexmap | 2.15.0 | Apache-2.0 OR MIT | MIT | <https://github.com/indexmap-rs/indexmap> |
| inout | 0.2.6 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/utils> |
| itoa | 1.0.19 | MIT OR Apache-2.0 | MIT | <https://github.com/dtolnay/itoa> |
| jiff | 1.1.1 | Unlicense OR MIT | MIT | <https://github.com/BurntSushi/jiff> |
| jiff-core | 1.1.1 | Unlicense OR MIT | MIT | <https://github.com/BurntSushi/jiff> |
| keccak | 0.2.4 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/sponges> |
| kem | 0.3.0 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/traits> |
| landlock | 0.4.8 | MIT OR Apache-2.0 | MIT | <https://github.com/landlock-lsm/rust-landlock> |
| lazy_static | 1.5.1 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-lang-nursery/lazy-static.rs> |
| lazy-regex | 3.6.2 | MIT | MIT | <https://github.com/Canop/lazy-regex> |
| libc | 0.2.192 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-lang/libc> |
| linux-raw-sys | 0.12.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | MIT | <https://github.com/sunfishcode/linux-raw-sys> |
| lock_api | 0.4.14 | MIT OR Apache-2.0 | MIT | <https://github.com/Amanieu/parking_lot> |
| log | 0.4.35 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-lang/log> |
| memchr | 2.8.4 | Unlicense OR MIT | MIT | <https://github.com/BurntSushi/memchr> |
| memmap2 | 0.9.12 | MIT OR Apache-2.0 | MIT | <https://github.com/RazrFalcon/memmap2-rs> |
| minimal-lexical | 0.2.1 | MIT OR Apache-2.0 | MIT | <https://github.com/Alexhuszagh/minimal-lexical> |
| miniz_oxide | 0.9.1 | MIT OR Zlib OR Apache-2.0 | MIT | <https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide> |
| mio | 1.2.6 | MIT | MIT | <https://github.com/tokio-rs/mio> |
| ml-dsa | 0.1.3 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/signatures> |
| ml-kem | 0.3.8 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/KEMs> |
| module-lattice | 0.2.7 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/KEMs> |
| nix | 0.31.4 | MIT | MIT | <https://github.com/nix-rust/nix> |
| nom | 7.1.3 | MIT | MIT | <https://github.com/Geal/nom> |
| num-bigint | 0.4.8 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-num/num-bigint> |
| num-bigint | 0.5.1 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-num/num-bigint> |
| num-conv | 0.2.2 | MIT OR Apache-2.0 | MIT | <https://github.com/jhpratt/num-conv> |
| num-integer | 0.1.47 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-num/num-integer> |
| num-traits | 0.2.19 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-num/num-traits> |
| oid-registry | 0.8.1 | MIT OR Apache-2.0 | MIT | <https://github.com/rusticata/oid-registry.git> |
| once_cell | 1.21.4 | MIT OR Apache-2.0 | MIT | <https://github.com/matklad/once_cell> |
| p256 | 0.14.0 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/elliptic-curves> |
| p384 | 0.14.0 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/elliptic-curves> |
| p521 | 0.14.1 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/elliptic-curves> |
| parking_lot_core | 0.9.12 | MIT OR Apache-2.0 | MIT | <https://github.com/Amanieu/parking_lot> |
| pbkdf2 | 0.13.0 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/password-hashes> |
| pem | 4.0.1 | MIT | MIT | <https://github.com/jcreekmore/pem-rs.git> |
| pem-rfc7468 | 1.0.0 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/formats> |
| pin-project-lite | 0.2.19 | Apache-2.0 OR MIT | MIT | <https://github.com/taiki-e/pin-project-lite> |
| pkcs1 | 0.8.0 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/formats> |
| pkcs8 | 0.11.0 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/formats> |
| poly1305 | 0.9.1 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/universal-hashes> |
| polyval | 0.7.3 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/universal-hashes> |
| powerfmt | 0.2.1 | MIT OR Apache-2.0 | MIT | <https://github.com/jhpratt/powerfmt> |
| primefield | 0.14.0 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/elliptic-curves> |
| primeorder | 0.14.0 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/elliptic-curves> |
| rand_core | 0.10.1 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-random/rand_core> |
| rand | 0.10.5 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-random/rand> |
| rcgen | 0.14.12 | MIT OR Apache-2.0 | MIT | <https://github.com/rustls/rcgen> |
| regex | 1.13.2 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-lang/regex> |
| regex-automata | 0.4.19 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-lang/regex> |
| regex-syntax | 0.8.12 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-lang/regex> |
| rfc6979 | 0.6.0 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/signatures> |
| ring | 0.17.14 | Apache-2.0 AND ISC | Apache-2.0, ISC | <https://github.com/briansmith/ring> |
| rsa | 0.10.0 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/RSA> |
| russh | 0.66.2 | Apache-2.0 | Apache-2.0 | <https://github.com/warp-tech/russh> |
| russh-cryptovec | 0.66.2 | Apache-2.0 | Apache-2.0 | <https://github.com/warp-tech/russh> |
| russh-sftp | 4.0.0 | Apache-2.0 | Apache-2.0 | <https://github.com/AspectUnk/russh-sftp> |
| russh-util | 0.66.0 | Apache-2.0 | Apache-2.0 | <https://github.com/warp-tech/russh> |
| rusticata-macros | 4.1.0 | MIT OR Apache-2.0 | MIT | <https://github.com/rusticata/rusticata-macros.git> |
| rustix | 1.1.7 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | MIT | <https://github.com/bytecodealliance/rustix> |
| rustls | 0.23.49 | Apache-2.0 OR ISC OR MIT | MIT | <https://github.com/rustls/rustls> |
| rustls-pki-types | 1.16.0 | MIT OR Apache-2.0 | MIT | <https://github.com/rustls/pki-types> |
| rustls-webpki | 0.103.17 | ISC | ISC | <https://github.com/rustls/webpki> |
| same-file | 1.0.6 | Unlicense OR MIT | MIT | <https://github.com/BurntSushi/same-file> |
| scopeguard | 1.2.0 | MIT OR Apache-2.0 | MIT | <https://github.com/bluss/scopeguard> |
| sec1 | 0.8.1 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/formats> |
| serde_bytes | 0.11.19 | MIT OR Apache-2.0 | MIT | <https://github.com/serde-rs/bytes> |
| serde_core | 1.0.230 | MIT OR Apache-2.0 | MIT | <https://github.com/serde-rs/serde> |
| serde_json | 1.0.157 | MIT OR Apache-2.0 | MIT | <https://github.com/serde-rs/json> |
| serde_spanned | 1.1.3 | MIT OR Apache-2.0 | MIT | <https://github.com/toml-rs/toml> |
| serde | 1.0.230 | MIT OR Apache-2.0 | MIT | <https://github.com/serde-rs/serde> |
| serdect | 0.4.3 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/formats> |
| sha1 | 0.11.0 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/hashes> |
| sha2 | 0.11.3 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/hashes> |
| sha3 | 0.12.0 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/hashes> |
| shake | 0.1.0 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/XOFs> |
| signal-hook-registry | 1.4.9 | MIT OR Apache-2.0 | MIT | <https://github.com/vorner/signal-hook> |
| signature | 3.0.0 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/traits> |
| simd-adler32 | 0.3.10 | MIT | MIT | <https://github.com/mcountryman/simd-adler32> |
| simdutf8 | 0.1.5 | MIT OR Apache-2.0 | MIT | <https://github.com/rusticstuff/simdutf8> |
| slab | 0.4.12 | MIT | MIT | <https://github.com/tokio-rs/slab> |
| smallvec | 1.16.7 | MIT OR Apache-2.0 | MIT | <https://github.com/smallvec/smallvec> |
| socket2 | 0.6.7 | MIT OR Apache-2.0 | MIT | <https://github.com/rust-lang/socket2> |
| spki | 0.8.1 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/formats> |
| sponge-cursor | 0.1.0 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/utils> |
| ssh-cipher | 0.4.0 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/SSH> |
| ssh-encoding | 0.4.2 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/SSH> |
| ssh-key | 0.7.1 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/SSH> |
| subtle | 2.6.1 | BSD-3-Clause | BSD-3-Clause | <https://github.com/dalek-cryptography/subtle> |
| suppaftp | 13.1.0 | MIT OR Apache-2.0 | MIT | <https://github.com/veeso/suppaftp> |
| tar | 0.4.47 | MIT OR Apache-2.0 | MIT | <https://github.com/composefs/tar-rs> |
| thiserror | 2.0.21 | MIT OR Apache-2.0 | MIT | <https://github.com/dtolnay/thiserror> |
| time | 0.3.55 | MIT OR Apache-2.0 | MIT | <https://github.com/time-rs/time> |
| time-core | 0.1.9 | MIT OR Apache-2.0 | MIT | <https://github.com/time-rs/time> |
| tokio | 1.55.0 | MIT | MIT | <https://github.com/tokio-rs/tokio> |
| tokio-rustls | 0.26.6 | MIT OR Apache-2.0 | MIT | <https://github.com/rustls/tokio-rustls> |
| tokio-util | 0.7.20 | MIT | MIT | <https://github.com/tokio-rs/tokio> |
| toml_datetime | 1.1.3+spec-1.1.0 | MIT OR Apache-2.0 | MIT | <https://github.com/toml-rs/toml> |
| toml_parser | 1.1.7+spec-1.1.0 | MIT OR Apache-2.0 | MIT | <https://github.com/toml-rs/toml> |
| toml_writer | 1.2.0+spec-1.1.0 | MIT OR Apache-2.0 | MIT | <https://github.com/toml-rs/toml> |
| toml | 1.2.3+spec-1.1.0 | MIT OR Apache-2.0 | MIT | <https://github.com/toml-rs/toml> |
| try-lock | 0.2.5 | MIT | MIT | <https://github.com/seanmonstar/try-lock> |
| typed-path | 0.13.0 | MIT OR Apache-2.0 | MIT | <https://github.com/chipsenkbeil/typed-path> |
| typenum | 1.20.1 | MIT OR Apache-2.0 | MIT | <https://github.com/paholg/typenum> |
| universal-hash | 0.6.1 | MIT OR Apache-2.0 | MIT | <https://github.com/RustCrypto/traits> |
| untrusted | 0.9.0 | ISC | ISC | <https://github.com/briansmith/untrusted> |
| walkdir | 2.5.1 | Unlicense OR MIT | MIT | <https://github.com/BurntSushi/walkdir> |
| want | 0.3.2 | MIT | MIT | <https://github.com/seanmonstar/want> |
| webpki-roots | 1.0.12 | CDLA-Permissive-2.0 | CDLA-Permissive-2.0 | <https://github.com/rustls/webpki-roots> |
| winnow | 1.0.5 | MIT | MIT | <https://github.com/winnow-rs/winnow> |
| wnaf | 0.14.1 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/elliptic-curves> |
| x509-parser | 0.18.1 | MIT OR Apache-2.0 | MIT | <https://github.com/rusticata/x509-parser.git> |
| yasna | 0.6.0 | MIT OR Apache-2.0 | MIT | <https://github.com/qnighy/yasna.rs> |
| zeroize | 1.9.2 | Apache-2.0 OR MIT | MIT | <https://github.com/RustCrypto/utils> |
| zip | 9.10.1 | MIT | MIT | <https://github.com/zip-rs/zip2> |
| zlib-rs | 0.6.10 | Zlib | Zlib | <https://github.com/trifectatechfoundation/zlib-rs> |
| zmij | 1.0.23 | MIT | MIT | <https://github.com/dtolnay/zmij> |

## Texts

### MIT

For all of these, each with its own line of copyright:

- aead-0.6.1: Copyright (c) 2019-2026 The RustCrypto Project Developers; Copyright (c) 2019 MobileCoin, LLC
- aes-0.9.4: Copyright (c) 2018-2024 The RustCrypto Project Developers; Copyright (c) 2018 Artyom Pavlov
- aes-gcm-0.11.1: Copyright (c) 2019-2026 The RustCrypto Project Developers
- aho-corasick-1.1.5: Copyright (c) 2015 Andrew Gallant
- asn1-rs-0.7.2: Copyright (c) 2017 Pierre Chifflier
- atomic-waker-1.1.2: Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors; Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors
- base16ct-1.0.0: Copyright (c) 2014 Steve "Sc00bz" Thomas (steve at tobtu dot com); Copyright (c) 2022-2025 The RustCrypto Project Developers
- base64-0.22.1: Copyright (c) 2015 Alice Maz
- base64-0.23.1: Copyright (c) 2025 Alice Maz, Marshall Pierce
- base64ct-1.8.3: Copyright (c) 2014 Steve "Sc00bz" Thomas (steve at tobtu dot com); Copyright (c) 2021-2025 The RustCrypto Project Developers
- bcrypt-pbkdf-0.11.0: Copyright (c) 2019 Jack Grigg; Copyright (c) 2019-2026 The RustCrypto Project Developers
- bit-vec-0.9.1: Copyright (c) 2023 The Rust Project Developers
- bitflags-2.13.2: Copyright (c) 2014 The Rust Project Developers
- block-buffer-0.12.3: Copyright (c) 2018-2025 The RustCrypto Project Developers
- block-padding-0.4.2: Copyright (c) 2018-2025 The RustCrypto Project Developers
- blowfish-0.10.0: Copyright (c) 2016-2024 The RustCrypto Project Developers
- bstr-1.14.0: Copyright (c) 2018-2019 Andrew Gallant
- byteorder-1.5.1: Copyright (c) 2015 Andrew Gallant
- bytes-1.12.2: Copyright (c) 2018 Carl Lerche
- cbc-0.2.1: Copyright (c) 2018-2022 RustCrypto Developers; Copyright (c) 2018 Artyom Pavlov
- cfg-if-1.0.5: Copyright (c) 2014 Alex Crichton
- chacha20-0.10.2: Copyright (c) 2019-2026 The RustCrypto Project Developers
- cipher-0.5.3: Copyright (c) 2016-2025 RustCrypto Developers
- cmov-0.5.4: Copyright (c) 2022-2026 The RustCrypto Project Developers
- const-oid-0.10.3: Copyright (c) 2020-2026 The RustCrypto Project Developers
- core_detect-1.0.0: Copyright (c) 2017-2020 The Rust Project Developers
- cpubits-0.1.1: Copyright (c) 2023-2026 The RustCrypto Project Developers
- cpufeatures-0.3.2: Copyright (c) 2020-2026 The RustCrypto Project Developers
- crc32fast-1.5.6: Copyright (c) 2018 Sam Rijs, Alex Crichton and contributors
- crossbeam-deque-0.8.8: Copyright (c) 2019 The Crossbeam Project Developers
- crossbeam-epoch-0.9.21: Copyright (c) 2019 The Crossbeam Project Developers
- crossbeam-utils-0.8.23: Copyright (c) 2019 The Crossbeam Project Developers
- crypto-bigint-0.7.12: Copyright (c) 2021-2026 The RustCrypto Project Developers
- crypto-common-0.2.2: Copyright (c) 2021-2026 RustCrypto Developers
- crypto-primes-0.7.2: Copyright 2022-\* Bogdan Opanchuk
- ctr-0.10.1: Copyright (c) 2018-2022 RustCrypto Developers; Copyright (c) 2018 Artyom Pavlov
- ctutils-0.4.9: Copyright (c) 2025-2026 The RustCrypto Project Developers
- dashmap-6.2.1: Copyright (c) 2019 Acrimon
- data-encoding-2.11.1: Copyright (c) 2015-2020 Julien Cretin; Copyright (c) 2017-2020 Google Inc.
- der-0.8.3: Copyright (c) 2020-2026 The RustCrypto Project Developers
- der-parser-10.0.0: Copyright (c) 2017 Pierre Chifflier
- deranged-0.5.9: Copyright (c) 2024 Jacob Pratt et al.
- des-0.9.0: Copyright (c) 2017-2024 The RustCrypto Project Developers; Copyright (c) 2017 Gulshan Singh, Antoni Boucher, Artyom Pavlov
- digest-0.11.3: Copyright (c) 2017-2025 RustCrypto Developers; Copyright (c) 2017 Artyom Pavlov
- ecdsa-0.17.1: Copyright (c) 2018-2026 RustCrypto Developers
- ed25519-3.0.0: Copyright (c) 2018-2026 RustCrypto Developers
- elliptic-curve-0.14.3: Copyright (c) 2020-2026 RustCrypto Developers
- encoding_rs_io-0.1.8: Copyright (c) 2015 Andrew Gallant
- encoding_rs-0.8.44: Copyright Mozilla Foundation
- enumflags2-0.7.12: Copyright (c) 2017-2023 Maik Klein, Maja Kądziołka
- equivalent-1.0.3: Copyright (c) 2016--2023
- errno-0.3.15: Copyright (c) 2014 Chris Wong
- ff-0.14.0: Copyright (c) 2017 Sean Bowe
- filetime-0.2.30: Copyright (c) 2014 Alex Crichton
- flate2-1.1.11: Copyright (c) 2014-2026 Alex Crichton
- futures-0.3.34: Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors
- futures-channel-0.3.34: Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors
- futures-core-0.3.34: Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors
- futures-executor-0.3.34: Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors
- futures-io-0.3.34: Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors
- futures-sink-0.3.34: Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors
- futures-task-0.3.34: Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors
- futures-util-0.3.34: Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors
- getrandom-0.2.17: Copyright (c) 2018-2024 The rust-random Project Developers; Copyright (c) 2014 The Rust Project Developers
- getrandom-0.4.4: Copyright (c) 2018-2026 The rust-random Project Developers; Copyright (c) 2014 The Rust Project Developers
- ghash-0.6.0: Copyright (c) 2019-2026 The RustCrypto Project Developers
- globset-0.4.22: Copyright (c) 2015 Andrew Gallant
- grep-matcher-0.1.9: Copyright (c) 2015 Andrew Gallant
- grep-regex-0.1.14: Copyright (c) 2015 Andrew Gallant
- grep-searcher-0.1.17: Copyright (c) 2015 Andrew Gallant
- hashbrown-0.14.5: Copyright (c) 2016 Amanieu d'Antras
- hashbrown-0.17.2: Copyright (c) 2016 Amanieu d'Antras
- hex-literal-1.1.0: Copyright (c) 2018-2025 The RustCrypto Project Developers; Copyright (c) 2018 Artyom Pavlov
- hkdf-0.13.0: Copyright (c) 2015-2018 Vlad Filippov; Copyright (c) 2018-2021 RustCrypto Developers
- hmac-0.13.0: Copyright (c) 2017 Artyom Pavlov
- http-1.6.0: Copyright (c) 2017 http-rs authors
- http-body-1.1.0: Copyright (c) 2019-2026 Sean McArthur & Hyper Contributors
- http-body-util-0.1.5: Copyright (c) 2019-2026 Sean McArthur & Hyper Contributors
- httparse-1.10.1: Copyright (c) 2015-2025 Sean McArthur
- httpdate-1.0.4: Copyright (c) 2016 Pyfisch
- hybrid-array-0.4.16: Copyright (c) 2022-2026 The RustCrypto Project Developers
- hyper-1.13.1: Copyright (c) 2014-2026 Sean McArthur
- hyper-util-0.1.22: Copyright (c) 2023-2025 Sean McArthur
- ignore-0.4.35: Copyright (c) 2015 Andrew Gallant
- indexmap-2.15.0: Copyright (c) 2016--2017
- inout-0.2.6: Copyright (c) 2022-2025 The RustCrypto Project Developers; Copyright (c) 2022 Artyom Pavlov
- jiff-1.1.1: Copyright (c) 2015 Andrew Gallant
- jiff-core-1.1.1: Copyright (c) 2015 Andrew Gallant
- keccak-0.2.4: Copyright (c) 2018-2026 The RustCrypto Project Developers
- kem-0.3.0: Copyright (c) 2021-2026 RustCrypto Developers
- landlock-0.4.8: Copyright (c) 2020 Mickaël Salaün
- lazy-regex-3.6.2: Copyright (c) 2018 Canop
- libc-0.2.192: Copyright (c) The Rust Project Developers
- lock_api-0.4.14: Copyright (c) 2016 The Rust Project Developers
- log-0.4.35: Copyright (c) 2014 The Rust Project Developers
- memchr-2.8.4: Copyright (c) 2015 Andrew Gallant
- memmap2-0.9.12: Copyright (c) 2020 Yevhenii Reizner; Copyright (c) 2015 Dan Burkert
- miniz_oxide-0.9.1: Copyright 2013-2014 RAD Game Tools and Valve Software; Copyright 2010-2014 Rich Geldreich and Tenacious Software LLC; Copyright (c) 2017 Frommi; Copyright (c) 2017-2024 oyvindln
- mio-1.2.6: Copyright (c) 2014 Carl Lerche and other MIO contributors
- ml-dsa-0.1.3: Copyright (c) 2024-2026 RustCrypto Developers
- ml-kem-0.3.8: Copyright (c) 2024-2026 RustCrypto Developers
- module-lattice-0.2.7: Copyright (c) 2024-2026 RustCrypto Developers
- nix-0.31.4: Copyright (c) 2015 Carl Lerche + nix-rust Authors
- nom-7.1.3: Copyright (c) 2014-2019 Geoffroy Couprie
- num-bigint-0.4.8: Copyright (c) 2014 The Rust Project Developers
- num-bigint-0.5.1: Copyright (c) 2014 The Rust Project Developers
- num-conv-0.2.2: Copyright (c) Jacob Pratt
- num-integer-0.1.47: Copyright (c) 2014 The Rust Project Developers
- num-traits-0.2.19: Copyright (c) 2014 The Rust Project Developers
- oid-registry-0.8.1: Copyright (c) 2017 Pierre Chifflier
- p256-0.14.0: Copyright (c) 2020-2026 RustCrypto Developers
- p384-0.14.0: Copyright (c) 2020-2021 RustCrypto Developers
- p521-0.14.1: Copyright (c) 2020-2026 RustCrypto Developers
- parking_lot_core-0.9.12: Copyright (c) 2016 The Rust Project Developers
- pbkdf2-0.13.0: Copyright (c) 2017 Artyom Pavlov; Copyright (c) 2018-2023 The RustCrypto Project Developers
- pem-4.0.1: Copyright (c) 2016 Jonathan Creekmore
- pem-rfc7468-1.0.0: Copyright (c) 2021-2025 The RustCrypto Project Developers
- pkcs1-0.8.0: Copyright (c) 2021-2026 The RustCrypto Project Developers
- pkcs8-0.11.0: Copyright (c) 2020-2026 The RustCrypto Project Developers
- poly1305-0.9.1: Copyright (c) 2015-2026 The RustCrypto Project Developers
- polyval-0.7.3: Copyright (c) 2019-2026 The RustCrypto Project Developers
- powerfmt-0.2.1: Copyright (c) 2023 Jacob Pratt et al.
- primefield-0.14.0: Copyright (c) 2024-2026 RustCrypto Developers
- primeorder-0.14.0: Copyright (c) 2020-2023 RustCrypto Developers
- rand_core-0.10.1: Copyright (c) 2018-2026 The Rand Project Developers
- rand-0.10.5: Copyright 2018 Developers of the Rand project; Copyright (c) 2014 The Rust Project Developers
- regex-1.13.2: Copyright (c) 2014 The Rust Project Developers
- regex-automata-0.4.19: Copyright (c) 2014 The Rust Project Developers
- regex-syntax-0.8.12: Copyright (c) 2014 The Rust Project Developers
- rfc6979-0.6.0: Copyright (c) 2018-2026 RustCrypto Developers
- rusticata-macros-4.1.0: Copyright (c) 2017 Pierre Chifflier
- rustls-0.23.49: Copyright (c) 2016 Joseph Birr-Pixton \<jpixton@gmail.com\>
- rustls-pki-types-1.16.0: Copyright (c) 2023 Dirkjan Ochtman \<dirkjan@ochtman.nl\>
- same-file-1.0.6: Copyright (c) 2017 Andrew Gallant
- scopeguard-1.2.0: Copyright (c) 2016-2019 Ulrik Sverdrup "bluss" and scopeguard developers
- sec1-0.8.1: Copyright (c) 2021-2026 The RustCrypto Project Developers
- serde_spanned-1.1.3: Copyright (c) Individual contributors
- serdect-0.4.3: Copyright (c) 2022-2025 The RustCrypto Project Developers
- sha1-0.11.0: Copyright (c) 2016-2026 The RustCrypto Project Developers; Copyright (c) 2016 Artyom Pavlov; Copyright (c) 2009-2013 Mozilla Foundation; Copyright (c) 2006-2009 Graydon Hoare
- sha2-0.11.3: Copyright (c) 2016-2026 The RustCrypto Project Developers; Copyright (c) 2016 Artyom Pavlov; Copyright (c) 2009-2013 Mozilla Foundation; Copyright (c) 2006-2009 Graydon Hoare
- sha3-0.12.0: Copyright (c) 2020-2026 The RustCrypto Project Developers; Copyright (c) 2016-2023 Artyom Pavlov, Marek Kotewicz; Copyright (c) 2014 Sébastien Martini; Copyright (c) 2009-2013 Mozilla Foundation; Copyright (c) 2006-2009 Graydon Hoare
- shake-0.1.0: Copyright (c) 2026 The RustCrypto Project Developers
- signal-hook-registry-1.4.9: Copyright (c) 2017 tokio-jsonrpc developers
- signature-3.0.0: Copyright (c) 2018-2026 RustCrypto Developers
- simd-adler32-0.3.10: Copyright (c) [2021] [Marvin Countryman]
- slab-0.4.12: Copyright (c) 2019 Carl Lerche
- smallvec-1.16.7: Copyright (c) 2018 The Servo Project Developers
- socket2-0.6.7: Copyright (c) 2014 Alex Crichton
- spki-0.8.1: Copyright (c) 2021-2026 The RustCrypto Project Developers
- sponge-cursor-0.1.0: Copyright (c) 2026 The RustCrypto Project Developers
- ssh-cipher-0.4.0: Copyright (c) 2023-2026 The RustCrypto Project Developers
- ssh-encoding-0.4.2: Copyright (c) 2021-2026 The RustCrypto Project Developers
- ssh-key-0.7.1: Copyright (c) 2021-2026 The RustCrypto Project Developers
- tar-0.4.47: Copyright (c) The tar-rs Project Contributors
- time-0.3.55: Copyright (c) Jacob Pratt et al.
- time-core-0.1.9: Copyright (c) Jacob Pratt et al.
- tokio-1.55.0: Copyright (c) Tokio Contributors
- tokio-rustls-0.26.6: Copyright (c) 2017 quininer kel
- tokio-util-0.7.20: Copyright (c) Tokio Contributors
- toml_datetime-1.1.3+spec-1.1.0: Copyright (c) Individual contributors
- toml_parser-1.1.7+spec-1.1.0: Copyright (c) Individual contributors
- toml_writer-1.2.0+spec-1.1.0: Copyright (c) Individual contributors
- toml-1.2.3+spec-1.1.0: Copyright (c) Individual contributors
- try-lock-0.2.5: Copyright (c) 2018-2023 Sean McArthur; Copyright (c) 2016 Alex Crichton
- typenum-1.20.1: Copyright (c) 2014 Paho Lurie-Gregg
- universal-hash-0.6.1: Copyright (c) 2019-2025 RustCrypto Developers
- walkdir-2.5.1: Copyright (c) 2015 Andrew Gallant
- want-0.3.2: Copyright (c) 2018-2019 Sean McArthur
- wnaf-0.14.1: Copyright (c) 2026 RustCrypto Developers; Copyright (c) 2018-2025 `group` crate developers
- x509-parser-0.18.1: Copyright (c) 2017 Pierre Chifflier
- yasna-0.6.0: Copyright (c) 2016 Masaki Hara
- zeroize-1.9.2: Copyright (c) 2018-2026 The RustCrypto Project Developers
- zip-9.10.1: Copyright (c) 2014 Mathijs van de Nes
- addr2line-0.25.0 (in Rust's library): Copyright (c) 2016-2018 The gimli Developers
- cfg-if-1.0.1 (in Rust's library): Copyright (c) 2014 Alex Crichton
- gimli-0.32.0 (in Rust's library): Copyright (c) 2015 The Rust Project Developers
- hashbrown-0.15.4 (in Rust's library): Copyright (c) 2016 Amanieu d'Antras
- libc-0.2.174 (in Rust's library): Copyright (c) 2014-2020 The Rust Project Developers
- memchr-2.7.5 (in Rust's library): Copyright (c) 2015 Andrew Gallant
- miniz_oxide-0.8.9 (in Rust's library): Copyright 2013-2014 RAD Game Tools and Valve Software; Copyright 2010-2014 Rich Geldreich and Tenacious Software LLC; Copyright (c) 2017 Frommi; Copyright (c) 2017-2026 oyvindln and miniz\_oxide github contributors
- object-0.37.1 (in Rust's library): Copyright (c) 2015 The Gimli Developers
- rustc-demangle-0.1.25 (in Rust's library): Copyright (c) 2014 Alex Crichton
- Rust's standard library: Copyright (c) The Rust Project Contributors
- Zig's runtime (arm64 only): Copyright (c) Zig contributors
- lucide-react (the page in the browser): Copyright (c) 2026 Lucide Icons and Contributors; copyright notice and this permission notice appear in all copies.; Copyright (c) 2013-present Cole Bemis
- tailwindcss (the page in the browser): Copyright (c) Tailwind Labs, Inc.

````text
Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

### Without a text of their own

The packages of these crates hold no file with the licence they name. The text of MIT is above, that of Apache-2.0 below; the authors are as the package says.

- russh-0.66.2: Apache-2.0, Pierre-Étienne Meunier \<pe@pijul.org\>
- russh-cryptovec-0.66.2: Apache-2.0, Pierre-Étienne Meunier \<pe@pijul.org\>, Eugeny \<e@ajenti.org
- russh-util-0.66.0: Apache-2.0, the authors of <https://github.com/warp-tech/russh>
- suppaftp-13.1.0: MIT, Christian Visintin \<christian.visintin@veeso.dev\>

````text
                                 Apache License
                           Version 2.0, January 2004
                        http://www.apache.org/licenses/

   TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

   1. Definitions.

      "License" shall mean the terms and conditions for use, reproduction,
      and distribution as defined by Sections 1 through 9 of this document.

      "Licensor" shall mean the copyright owner or entity authorized by
      the copyright owner that is granting the License.

      "Legal Entity" shall mean the union of the acting entity and all
      other entities that control, are controlled by, or are under common
      control with that entity. For the purposes of this definition,
      "control" means (i) the power, direct or indirect, to cause the
      direction or management of such entity, whether by contract or
      otherwise, or (ii) ownership of fifty percent (50%) or more of the
      outstanding shares, or (iii) beneficial ownership of such entity.

      "You" (or "Your") shall mean an individual or Legal Entity
      exercising permissions granted by this License.

      "Source" form shall mean the preferred form for making modifications,
      including but not limited to software source code, documentation
      source, and configuration files.

      "Object" form shall mean any form resulting from mechanical
      transformation or translation of a Source form, including but
      not limited to compiled object code, generated documentation,
      and conversions to other media types.

      "Work" shall mean the work of authorship, whether in Source or
      Object form, made available under the License, as indicated by a
      copyright notice that is included in or attached to the work
      (an example is provided in the Appendix below).

      "Derivative Works" shall mean any work, whether in Source or Object
      form, that is based on (or derived from) the Work and for which the
      editorial revisions, annotations, elaborations, or other modifications
      represent, as a whole, an original work of authorship. For the purposes
      of this License, Derivative Works shall not include works that remain
      separable from, or merely link (or bind by name) to the interfaces of,
      the Work and Derivative Works thereof.

      "Contribution" shall mean any work of authorship, including
      the original version of the Work and any modifications or additions
      to that Work or Derivative Works thereof, that is intentionally
      submitted to Licensor for inclusion in the Work by the copyright owner
      or by an individual or Legal Entity authorized to submit on behalf of
      the copyright owner. For the purposes of this definition, "submitted"
      means any form of electronic, verbal, or written communication sent
      to the Licensor or its representatives, including but not limited to
      communication on electronic mailing lists, source code control systems,
      and issue tracking systems that are managed by, or on behalf of, the
      Licensor for the purpose of discussing and improving the Work, but
      excluding communication that is conspicuously marked or otherwise
      designated in writing by the copyright owner as "Not a Contribution."

      "Contributor" shall mean Licensor and any individual or Legal Entity
      on behalf of whom a Contribution has been received by Licensor and
      subsequently incorporated within the Work.

   2. Grant of Copyright License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      copyright license to reproduce, prepare Derivative Works of,
      publicly display, publicly perform, sublicense, and distribute the
      Work and such Derivative Works in Source or Object form.

   3. Grant of Patent License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      (except as stated in this section) patent license to make, have made,
      use, offer to sell, sell, import, and otherwise transfer the Work,
      where such license applies only to those patent claims licensable
      by such Contributor that are necessarily infringed by their
      Contribution(s) alone or by combination of their Contribution(s)
      with the Work to which such Contribution(s) was submitted. If You
      institute patent litigation against any entity (including a
      cross-claim or counterclaim in a lawsuit) alleging that the Work
      or a Contribution incorporated within the Work constitutes direct
      or contributory patent infringement, then any patent licenses
      granted to You under this License for that Work shall terminate
      as of the date such litigation is filed.

   4. Redistribution. You may reproduce and distribute copies of the
      Work or Derivative Works thereof in any medium, with or without
      modifications, and in Source or Object form, provided that You
      meet the following conditions:

      (a) You must give any other recipients of the Work or
          Derivative Works a copy of this License; and

      (b) You must cause any modified files to carry prominent notices
          stating that You changed the files; and

      (c) You must retain, in the Source form of any Derivative Works
          that You distribute, all copyright, patent, trademark, and
          attribution notices from the Source form of the Work,
          excluding those notices that do not pertain to any part of
          the Derivative Works; and

      (d) If the Work includes a "NOTICE" text file as part of its
          distribution, then any Derivative Works that You distribute must
          include a readable copy of the attribution notices contained
          within such NOTICE file, excluding those notices that do not
          pertain to any part of the Derivative Works, in at least one
          of the following places: within a NOTICE text file distributed
          as part of the Derivative Works; within the Source form or
          documentation, if provided along with the Derivative Works; or,
          within a display generated by the Derivative Works, if and
          wherever such third-party notices normally appear. The contents
          of the NOTICE file are for informational purposes only and
          do not modify the License. You may add Your own attribution
          notices within Derivative Works that You distribute, alongside
          or as an addendum to the NOTICE text from the Work, provided
          that such additional attribution notices cannot be construed
          as modifying the License.

      You may add Your own copyright statement to Your modifications and
      may provide additional or different license terms and conditions
      for use, reproduction, or distribution of Your modifications, or
      for any such Derivative Works as a whole, provided Your use,
      reproduction, and distribution of the Work otherwise complies with
      the conditions stated in this License.

   5. Submission of Contributions. Unless You explicitly state otherwise,
      any Contribution intentionally submitted for inclusion in the Work
      by You to the Licensor shall be under the terms and conditions of
      this License, without any additional terms or conditions.
      Notwithstanding the above, nothing herein shall supersede or modify
      the terms of any separate license agreement you may have executed
      with Licensor regarding such Contributions.

   6. Trademarks. This License does not grant permission to use the trade
      names, trademarks, service marks, or product names of the Licensor,
      except as required for reasonable and customary use in describing the
      origin of the Work and reproducing the content of the NOTICE file.

   7. Disclaimer of Warranty. Unless required by applicable law or
      agreed to in writing, Licensor provides the Work (and each
      Contributor provides its Contributions) on an "AS IS" BASIS,
      WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or
      implied, including, without limitation, any warranties or conditions
      of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A
      PARTICULAR PURPOSE. You are solely responsible for determining the
      appropriateness of using or redistributing the Work and assume any
      risks associated with Your exercise of permissions under this License.

   8. Limitation of Liability. In no event and under no legal theory,
      whether in tort (including negligence), contract, or otherwise,
      unless required by applicable law (such as deliberate and grossly
      negligent acts) or agreed to in writing, shall any Contributor be
      liable to You for damages, including any direct, indirect, special,
      incidental, or consequential damages of any character arising as a
      result of this License or out of the use or inability to use the
      Work (including but not limited to damages for loss of goodwill,
      work stoppage, computer failure or malfunction, or any and all
      other commercial damages or losses), even if such Contributor
      has been advised of the possibility of such damages.

   9. Accepting Warranty or Additional Liability. While redistributing
      the Work or Derivative Works thereof, You may choose to offer,
      and charge a fee for, acceptance of support, warranty, indemnity,
      or other liability obligations and/or rights consistent with this
      License. However, in accepting such obligations, You may act only
      on Your own behalf and on Your sole responsibility, not on behalf
      of any other Contributor, and only if You agree to indemnify,
      defend, and hold each Contributor harmless for any liability
      incurred by, or claims asserted against, such Contributor by reason
      of your accepting any such warranty or additional liability.

   END OF TERMS AND CONDITIONS

   APPENDIX: How to apply the Apache License to your work.

      To apply the Apache License to your work, attach the following
      boilerplate notice, with the fields enclosed by brackets "[]"
      replaced with your own identifying information. (Don't include
      the brackets!)  The text should be enclosed in the appropriate
      comment syntax for the file format. We also recommend that a
      file or class name and description of purpose be included on the
      same "printed page" as the copyright notice for easier
      identification within third-party archives.

   Copyright [yyyy] [name of copyright owner]

   Licensed under the Apache License, Version 2.0 (the "License");
   you may not use this file except in compliance with the License.
   You may obtain a copy of the License at

       http://www.apache.org/licenses/LICENSE-2.0

   Unless required by applicable law or agreed to in writing, software
   distributed under the License is distributed on an "AS IS" BASIS,
   WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
   See the License for the specific language governing permissions and
   limitations under the License.
````

### adler2-2.0.1, atomic-waker-1.1.2, group-0.14.0, itoa-1.0.19, lazy_static-1.5.1, linux-raw-sys-0.12.1, minimal-lexical-0.2.1, once_cell-1.21.4, pin-project-lite-0.2.19, rsa-0.10.0, rustix-1.1.7, serde_bytes-0.11.19, serde_core-1.0.230, serde_json-1.0.157, serde-1.0.230, thiserror-2.0.21, typed-path-0.13.0, zmij-1.0.23, adler2-2.0.1 (in Rust's library)

````text
Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

### aho-corasick-1.1.5, byteorder-1.5.1, globset-0.4.22, ignore-0.4.35, jiff-1.1.1, jiff-core-1.1.1, memchr-2.8.4, same-file-1.0.6, walkdir-2.5.1

````text
This project is dual-licensed under the Unlicense and MIT licenses.

You may use this code under the terms of either license.
````

### bstr-1.14.0

````text
This project is licensed under either of

 * Apache License, Version 2.0, ([LICENSE-APACHE](LICENSE-APACHE) or
   https://www.apache.org/licenses/LICENSE-2.0)
 * MIT license ([LICENSE-MIT](LICENSE-MIT) or
   https://opensource.org/licenses/MIT)

at your option.
````

### constant_time_eq-0.6.2

````text
Permission is hereby granted, free of charge, to any person obtaining a
copy of this software and associated documentation files (the
"Software"), to deal in the Software without restriction, including
without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to
permit persons to whom the Software is furnished to do so.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS
OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT,
TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
````

### curve25519-dalek-5.1.0

````text
Copyright (c) 2016-2021 isis agora lovecruft. All rights reserved.
Copyright (c) 2016-2021 Henry de Valence. All rights reserved.
Copyright (c) 2025-2026 The Beneficial AI Foundation. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

1. Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its
contributors may be used to endorse or promote products derived from
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS
IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED
TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A
PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED
TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR
PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
````

### ed25519-dalek-3.0.0

````text
Copyright (c) 2017-2019 isis agora lovecruft. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

1. Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its
contributors may be used to endorse or promote products derived from
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS
IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED
TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A
PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED
TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR
PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
````

### encoding_rs_io-0.1.8

````text
This project is licensed under either of

 * Apache License, Version 2.0, ([LICENSE-APACHE](LICENSE-APACHE) or
   http://www.apache.org/licenses/LICENSE-2.0)
 * MIT license ([LICENSE-MIT](LICENSE-MIT) or
   http://opensource.org/licenses/MIT)

at your option.
````

### encoding_rs-0.8.44

````text
encoding_rs is copyright Mozilla Foundation.

Licensed under the Apache License, Version 2.0
<LICENSE-APACHE or
https://www.apache.org/licenses/LICENSE-2.0> or the MIT
license <LICENSE-MIT or https://opensource.org/licenses/MIT>,
at your option. All files in the project carrying such
notice may not be copied, modified, or distributed except
according to those terms.

This crate includes data derived from the data files supplied
with the WHATWG Encoding Standard, which, when incorporated into
source code, are licensed under the BSD 3-Clause License
<LICENSE-WHATWG>.

Test code within encoding_rs is dedicated to the Public Domain when so
designated (see the individual files for PD/CC0-dedicated sections).
````

### encoding_rs-0.8.44

````text
Copyright © WHATWG (Apple, Google, Mozilla, Microsoft).

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its
   contributors may be used to endorse or promote products derived from
   this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
````

### group-0.14.0

````text
Copyrights in the "group" library are retained by their contributors. No
copyright assignment is required to contribute to the "group" library.

The "group" library is licensed under either of

 * Apache License, Version 2.0, (see ./LICENSE-APACHE or http://www.apache.org/licenses/LICENSE-2.0)
 * MIT license (see ./LICENSE-MIT or http://opensource.org/licenses/MIT)

at your option.

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in the work by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or
conditions.
````

### landlock-0.4.8

````text
Copyright 2020 Mickaël Salaün

Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
https://www.apache.org/licenses/LICENSE-2.0> or the MIT license
<LICENSE-MIT or https://opensource.org/licenses/MIT>, at your
option. All files in the project carrying such notice may not be
copied, modified, or distributed except according to those terms.
````

### linux-raw-sys-0.12.1

````text
Short version for non-lawyers:

`linux-raw-sys` is triple-licensed under Apache 2.0 with the LLVM Exception,
Apache 2.0, and MIT terms.


Longer version:

Copyrights in the `linux-raw-sys` project are retained by their contributors.
No copyright assignment is required to contribute to the `linux-raw-sys`
project.

Some files include code derived from Rust's `libstd`; see the comments in
the code for details.

Except as otherwise noted (below and/or in individual files), `linux-raw-sys`
is licensed under:

 - the Apache License, Version 2.0, with the LLVM Exception
   <LICENSE-Apache-2.0_WITH_LLVM-exception> or
   <http://llvm.org/foundation/relicensing/LICENSE.txt>
 - the Apache License, Version 2.0
   <LICENSE-APACHE> or
   <http://www.apache.org/licenses/LICENSE-2.0>,
 - or the MIT license
   <LICENSE-MIT> or
   <http://opensource.org/licenses/MIT>,

at your option.
````

### minimal-lexical-0.2.1

````text
Minimal-lexical is dual licensed under the Apache 2.0 license as well as the MIT
license. See the LICENCE-MIT and the LICENCE-APACHE files for the licenses.

---

`src/bellerophon.rs` is loosely based off the Golang implementation,
found [here](https://github.com/golang/go/blob/b10849fbb97a2244c086991b4623ae9f32c212d0/src/strconv/extfloat.go).
That code (used if the `compact` feature is enabled) is subject to a
[3-clause BSD license](https://github.com/golang/go/blob/b10849fbb97a2244c086991b4623ae9f32c212d0/LICENSE):

Copyright (c) 2009 The Go Authors. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
   * Neither the name of Google Inc. nor the names of its
contributors may be used to endorse or promote products derived from
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
````

### rand_core-0.10.1

````text
Copyrights in the Rand project are retained by their contributors. No
copyright assignment is required to contribute to the Rand project.

For full authorship information, see the version control history.

Except as otherwise noted (below and/or in individual files), Rand is
licensed under the Apache License, Version 2.0 <LICENSE-APACHE> or
<http://www.apache.org/licenses/LICENSE-2.0> or the MIT license
<LICENSE-MIT> or <http://opensource.org/licenses/MIT>, at your option.
````

### rand-0.10.5

````text
Copyrights in the Rand project are retained by their contributors. No
copyright assignment is required to contribute to the Rand project.

For full authorship information, see the version control history.

Except as otherwise noted (below and/or in individual files), Rand is
licensed under the Apache License, Version 2.0 <LICENSE-APACHE> or
<https://www.apache.org/licenses/LICENSE-2.0> or the MIT license
<LICENSE-MIT> or <https://opensource.org/license/mit>, at your option.

The Rand project includes code from the Rust project
published under these same licenses.
````

### rcgen-0.14.12

````text
Copyright (c) 2019-2026 est31 <MTest31@outlook.com> and contributors

Licensed under MIT or Apache License 2.0,
at your option.

The full list of contributors can be obtained by looking
at the VCS log (originally, this crate was git versioned,
there you can do "git shortlog -sn" for this task).

MIT License
-----------

The MIT License (MIT)

Copyright (c) 2019-2026 est31 <MTest31@outlook.com> and contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.



Apache License, version 2.0
---------------------------
                                 Apache License
                           Version 2.0, January 2004
                        http://www.apache.org/licenses/

   TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

   1. Definitions.

      "License" shall mean the terms and conditions for use, reproduction,
      and distribution as defined by Sections 1 through 9 of this document.

      "Licensor" shall mean the copyright owner or entity authorized by
      the copyright owner that is granting the License.

      "Legal Entity" shall mean the union of the acting entity and all
      other entities that control, are controlled by, or are under common
      control with that entity. For the purposes of this definition,
      "control" means (i) the power, direct or indirect, to cause the
      direction or management of such entity, whether by contract or
      otherwise, or (ii) ownership of fifty percent (50%) or more of the
      outstanding shares, or (iii) beneficial ownership of such entity.

      "You" (or "Your") shall mean an individual or Legal Entity
      exercising permissions granted by this License.

      "Source" form shall mean the preferred form for making modifications,
      including but not limited to software source code, documentation
      source, and configuration files.

      "Object" form shall mean any form resulting from mechanical
      transformation or translation of a Source form, including but
      not limited to compiled object code, generated documentation,
      and conversions to other media types.

      "Work" shall mean the work of authorship, whether in Source or
      Object form, made available under the License, as indicated by a
      copyright notice that is included in or attached to the work
      (an example is provided in the Appendix below).

      "Derivative Works" shall mean any work, whether in Source or Object
      form, that is based on (or derived from) the Work and for which the
      editorial revisions, annotations, elaborations, or other modifications
      represent, as a whole, an original work of authorship. For the purposes
      of this License, Derivative Works shall not include works that remain
      separable from, or merely link (or bind by name) to the interfaces of,
      the Work and Derivative Works thereof.

      "Contribution" shall mean any work of authorship, including
      the original version of the Work and any modifications or additions
      to that Work or Derivative Works thereof, that is intentionally
      submitted to Licensor for inclusion in the Work by the copyright owner
      or by an individual or Legal Entity authorized to submit on behalf of
      the copyright owner. For the purposes of this definition, "submitted"
      means any form of electronic, verbal, or written communication sent
      to the Licensor or its representatives, including but not limited to
      communication on electronic mailing lists, source code control systems,
      and issue tracking systems that are managed by, or on behalf of, the
      Licensor for the purpose of discussing and improving the Work, but
      excluding communication that is conspicuously marked or otherwise
      designated in writing by the copyright owner as "Not a Contribution."

      "Contributor" shall mean Licensor and any individual or Legal Entity
      on behalf of whom a Contribution has been received by Licensor and
      subsequently incorporated within the Work.

   2. Grant of Copyright License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      copyright license to reproduce, prepare Derivative Works of,
      publicly display, publicly perform, sublicense, and distribute the
      Work and such Derivative Works in Source or Object form.

   3. Grant of Patent License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      (except as stated in this section) patent license to make, have made,
      use, offer to sell, sell, import, and otherwise transfer the Work,
      where such license applies only to those patent claims licensable
      by such Contributor that are necessarily infringed by their
      Contribution(s) alone or by combination of their Contribution(s)
      with the Work to which such Contribution(s) was submitted. If You
      institute patent litigation against any entity (including a
      cross-claim or counterclaim in a lawsuit) alleging that the Work
      or a Contribution incorporated within the Work constitutes direct
      or contributory patent infringement, then any patent licenses
      granted to You under this License for that Work shall terminate
      as of the date such litigation is filed.

   4. Redistribution. You may reproduce and distribute copies of the
      Work or Derivative Works thereof in any medium, with or without
      modifications, and in Source or Object form, provided that You
      meet the following conditions:

      (a) You must give any other recipients of the Work or
          Derivative Works a copy of this License; and

      (b) You must cause any modified files to carry prominent notices
          stating that You changed the files; and

      (c) You must retain, in the Source form of any Derivative Works
          that You distribute, all copyright, patent, trademark, and
          attribution notices from the Source form of the Work,
          excluding those notices that do not pertain to any part of
          the Derivative Works; and

      (d) If the Work includes a "NOTICE" text file as part of its
          distribution, then any Derivative Works that You distribute must
          include a readable copy of the attribution notices contained
          within such NOTICE file, excluding those notices that do not
          pertain to any part of the Derivative Works, in at least one
          of the following places: within a NOTICE text file distributed
          as part of the Derivative Works; within the Source form or
          documentation, if provided along with the Derivative Works; or,
          within a display generated by the Derivative Works, if and
          wherever such third-party notices normally appear. The contents
          of the NOTICE file are for informational purposes only and
          do not modify the License. You may add Your own attribution
          notices within Derivative Works that You distribute, alongside
          or as an addendum to the NOTICE text from the Work, provided
          that such additional attribution notices cannot be construed
          as modifying the License.

      You may add Your own copyright statement to Your modifications and
      may provide additional or different license terms and conditions
      for use, reproduction, or distribution of Your modifications, or
      for any such Derivative Works as a whole, provided Your use,
      reproduction, and distribution of the Work otherwise complies with
      the conditions stated in this License.

   5. Submission of Contributions. Unless You explicitly state otherwise,
      any Contribution intentionally submitted for inclusion in the Work
      by You to the Licensor shall be under the terms and conditions of
      this License, without any additional terms or conditions.
      Notwithstanding the above, nothing herein shall supersede or modify
      the terms of any separate license agreement you may have executed
      with Licensor regarding such Contributions.

   6. Trademarks. This License does not grant permission to use the trade
      names, trademarks, service marks, or product names of the Licensor,
      except as required for reasonable and customary use in describing the
      origin of the Work and reproducing the content of the NOTICE file.

   7. Disclaimer of Warranty. Unless required by applicable law or
      agreed to in writing, Licensor provides the Work (and each
      Contributor provides its Contributions) on an "AS IS" BASIS,
      WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or
      implied, including, without limitation, any warranties or conditions
      of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A
      PARTICULAR PURPOSE. You are solely responsible for determining the
      appropriateness of using or redistributing the Work and assume any
      risks associated with Your exercise of permissions under this License.

   8. Limitation of Liability. In no event and under no legal theory,
      whether in tort (including negligence), contract, or otherwise,
      unless required by applicable law (such as deliberate and grossly
      negligent acts) or agreed to in writing, shall any Contributor be
      liable to You for damages, including any direct, indirect, special,
      incidental, or consequential damages of any character arising as a
      result of this License or out of the use or inability to use the
      Work (including but not limited to damages for loss of goodwill,
      work stoppage, computer failure or malfunction, or any and all
      other commercial damages or losses), even if such Contributor
      has been advised of the possibility of such damages.

   9. Accepting Warranty or Additional Liability. While redistributing
      the Work or Derivative Works thereof, You may choose to offer,
      and charge a fee for, acceptance of support, warranty, indemnity,
      or other liability obligations and/or rights consistent with this
      License. However, in accepting such obligations, You may act only
      on Your own behalf and on Your sole responsibility, not on behalf
      of any other Contributor, and only if You agree to indemnify,
      defend, and hold each Contributor harmless for any liability
      incurred by, or claims asserted against, such Contributor by reason
      of your accepting any such warranty or additional liability.

   END OF TERMS AND CONDITIONS
````

### ring-0.17.14

````text
*ring* uses an "ISC" license, like BoringSSL used to use, for new code
files. See LICENSE-other-bits for the text of that license.

See LICENSE-BoringSSL for code that was sourced from BoringSSL under the
Apache 2.0 license. Some code that was sourced from BoringSSL under the ISC
license. In each case, the license info is at the top of the file.

See src/polyfill/once_cell/LICENSE-APACHE and src/polyfill/once_cell/LICENSE-MIT
for the license to code that was sourced from the once_cell project.
````

### ring-0.17.14

````text
                                 Apache License
                           Version 2.0, January 2004
                        http://www.apache.org/licenses/

   TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

   1. Definitions.

      "License" shall mean the terms and conditions for use, reproduction,
      and distribution as defined by Sections 1 through 9 of this document.

      "Licensor" shall mean the copyright owner or entity authorized by
      the copyright owner that is granting the License.

      "Legal Entity" shall mean the union of the acting entity and all
      other entities that control, are controlled by, or are under common
      control with that entity. For the purposes of this definition,
      "control" means (i) the power, direct or indirect, to cause the
      direction or management of such entity, whether by contract or
      otherwise, or (ii) ownership of fifty percent (50%) or more of the
      outstanding shares, or (iii) beneficial ownership of such entity.

      "You" (or "Your") shall mean an individual or Legal Entity
      exercising permissions granted by this License.

      "Source" form shall mean the preferred form for making modifications,
      including but not limited to software source code, documentation
      source, and configuration files.

      "Object" form shall mean any form resulting from mechanical
      transformation or translation of a Source form, including but
      not limited to compiled object code, generated documentation,
      and conversions to other media types.

      "Work" shall mean the work of authorship, whether in Source or
      Object form, made available under the License, as indicated by a
      copyright notice that is included in or attached to the work
      (an example is provided in the Appendix below).

      "Derivative Works" shall mean any work, whether in Source or Object
      form, that is based on (or derived from) the Work and for which the
      editorial revisions, annotations, elaborations, or other modifications
      represent, as a whole, an original work of authorship. For the purposes
      of this License, Derivative Works shall not include works that remain
      separable from, or merely link (or bind by name) to the interfaces of,
      the Work and Derivative Works thereof.

      "Contribution" shall mean any work of authorship, including
      the original version of the Work and any modifications or additions
      to that Work or Derivative Works thereof, that is intentionally
      submitted to Licensor for inclusion in the Work by the copyright owner
      or by an individual or Legal Entity authorized to submit on behalf of
      the copyright owner. For the purposes of this definition, "submitted"
      means any form of electronic, verbal, or written communication sent
      to the Licensor or its representatives, including but not limited to
      communication on electronic mailing lists, source code control systems,
      and issue tracking systems that are managed by, or on behalf of, the
      Licensor for the purpose of discussing and improving the Work, but
      excluding communication that is conspicuously marked or otherwise
      designated in writing by the copyright owner as "Not a Contribution."

      "Contributor" shall mean Licensor and any individual or Legal Entity
      on behalf of whom a Contribution has been received by Licensor and
      subsequently incorporated within the Work.

   2. Grant of Copyright License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      copyright license to reproduce, prepare Derivative Works of,
      publicly display, publicly perform, sublicense, and distribute the
      Work and such Derivative Works in Source or Object form.

   3. Grant of Patent License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      (except as stated in this section) patent license to make, have made,
      use, offer to sell, sell, import, and otherwise transfer the Work,
      where such license applies only to those patent claims licensable
      by such Contributor that are necessarily infringed by their
      Contribution(s) alone or by combination of their Contribution(s)
      with the Work to which such Contribution(s) was submitted. If You
      institute patent litigation against any entity (including a
      cross-claim or counterclaim in a lawsuit) alleging that the Work
      or a Contribution incorporated within the Work constitutes direct
      or contributory patent infringement, then any patent licenses
      granted to You under this License for that Work shall terminate
      as of the date such litigation is filed.

   4. Redistribution. You may reproduce and distribute copies of the
      Work or Derivative Works thereof in any medium, with or without
      modifications, and in Source or Object form, provided that You
      meet the following conditions:

      (a) You must give any other recipients of the Work or
          Derivative Works a copy of this License; and

      (b) You must cause any modified files to carry prominent notices
          stating that You changed the files; and

      (c) You must retain, in the Source form of any Derivative Works
          that You distribute, all copyright, patent, trademark, and
          attribution notices from the Source form of the Work,
          excluding those notices that do not pertain to any part of
          the Derivative Works; and

      (d) If the Work includes a "NOTICE" text file as part of its
          distribution, then any Derivative Works that You distribute must
          include a readable copy of the attribution notices contained
          within such NOTICE file, excluding those notices that do not
          pertain to any part of the Derivative Works, in at least one
          of the following places: within a NOTICE text file distributed
          as part of the Derivative Works; within the Source form or
          documentation, if provided along with the Derivative Works; or,
          within a display generated by the Derivative Works, if and
          wherever such third-party notices normally appear. The contents
          of the NOTICE file are for informational purposes only and
          do not modify the License. You may add Your own attribution
          notices within Derivative Works that You distribute, alongside
          or as an addendum to the NOTICE text from the Work, provided
          that such additional attribution notices cannot be construed
          as modifying the License.

      You may add Your own copyright statement to Your modifications and
      may provide additional or different license terms and conditions
      for use, reproduction, or distribution of Your modifications, or
      for any such Derivative Works as a whole, provided Your use,
      reproduction, and distribution of the Work otherwise complies with
      the conditions stated in this License.

   5. Submission of Contributions. Unless You explicitly state otherwise,
      any Contribution intentionally submitted for inclusion in the Work
      by You to the Licensor shall be under the terms and conditions of
      this License, without any additional terms or conditions.
      Notwithstanding the above, nothing herein shall supersede or modify
      the terms of any separate license agreement you may have executed
      with Licensor regarding such Contributions.

   6. Trademarks. This License does not grant permission to use the trade
      names, trademarks, service marks, or product names of the Licensor,
      except as required for reasonable and customary use in describing the
      origin of the Work and reproducing the content of the NOTICE file.

   7. Disclaimer of Warranty. Unless required by applicable law or
      agreed to in writing, Licensor provides the Work (and each
      Contributor provides its Contributions) on an "AS IS" BASIS,
      WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or
      implied, including, without limitation, any warranties or conditions
      of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A
      PARTICULAR PURPOSE. You are solely responsible for determining the
      appropriateness of using or redistributing the Work and assume any
      risks associated with Your exercise of permissions under this License.

   8. Limitation of Liability. In no event and under no legal theory,
      whether in tort (including negligence), contract, or otherwise,
      unless required by applicable law (such as deliberate and grossly
      negligent acts) or agreed to in writing, shall any Contributor be
      liable to You for damages, including any direct, indirect, special,
      incidental, or consequential damages of any character arising as a
      result of this License or out of the use or inability to use the
      Work (including but not limited to damages for loss of goodwill,
      work stoppage, computer failure or malfunction, or any and all
      other commercial damages or losses), even if such Contributor
      has been advised of the possibility of such damages.

   9. Accepting Warranty or Additional Liability. While redistributing
      the Work or Derivative Works thereof, You may choose to offer,
      and charge a fee for, acceptance of support, warranty, indemnity,
      or other liability obligations and/or rights consistent with this
      License. However, in accepting such obligations, You may act only
      on Your own behalf and on Your sole responsibility, not on behalf
      of any other Contributor, and only if You agree to indemnify,
      defend, and hold each Contributor harmless for any liability
      incurred by, or claims asserted against, such Contributor by reason
      of your accepting any such warranty or additional liability.

   END OF TERMS AND CONDITIONS

   APPENDIX: How to apply the Apache License to your work.

      To apply the Apache License to your work, attach the following
      boilerplate notice, with the fields enclosed by brackets "[]"
      replaced with your own identifying information. (Don't include
      the brackets!)  The text should be enclosed in the appropriate
      comment syntax for the file format. We also recommend that a
      file or class name and description of purpose be included on the
      same "printed page" as the copyright notice for easier
      identification within third-party archives.

   Copyright [yyyy] [name of copyright owner]

   Licensed under the Apache License, Version 2.0 (the "License");
   you may not use this file except in compliance with the License.
   You may obtain a copy of the License at

       http://www.apache.org/licenses/LICENSE-2.0

   Unless required by applicable law or agreed to in writing, software
   distributed under the License is distributed on an "AS IS" BASIS,
   WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
   See the License for the specific language governing permissions and
   limitations under the License.


Licenses for support code
-------------------------

Parts of the TLS test suite are under the Go license. This code is not included
in BoringSSL (i.e. libcrypto and libssl) when compiled, however, so
distributing code linked against BoringSSL does not trigger this license:

Copyright (c) 2009 The Go Authors. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
   * Neither the name of Google Inc. nor the names of its
contributors may be used to endorse or promote products derived from
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.


BoringSSL uses the Chromium test infrastructure to run a continuous build,
trybots etc. The scripts which manage this, and the script for generating build
metadata, are under the Chromium license. Distributing code linked against
BoringSSL does not trigger this license.

Copyright 2015 The Chromium Authors. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
   * Neither the name of Google Inc. nor the names of its
contributors may be used to endorse or promote products derived from
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
````

### ring-0.17.14

````text
Copyright 2015-2025 Brian Smith.

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY
SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN ACTION
OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF OR IN
CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
````

### russh-sftp-4.0.0

````text
                                 Apache License
                           Version 2.0, January 2004
                        http://www.apache.org/licenses/

   TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

   1. Definitions.

      "License" shall mean the terms and conditions for use, reproduction,
      and distribution as defined by Sections 1 through 9 of this document.

      "Licensor" shall mean the copyright owner or entity authorized by
      the copyright owner that is granting the License.

      "Legal Entity" shall mean the union of the acting entity and all
      other entities that control, are controlled by, or are under common
      control with that entity. For the purposes of this definition,
      "control" means (i) the power, direct or indirect, to cause the
      direction or management of such entity, whether by contract or
      otherwise, or (ii) ownership of fifty percent (50%) or more of the
      outstanding shares, or (iii) beneficial ownership of such entity.

      "You" (or "Your") shall mean an individual or Legal Entity
      exercising permissions granted by this License.

      "Source" form shall mean the preferred form for making modifications,
      including but not limited to software source code, documentation
      source, and configuration files.

      "Object" form shall mean any form resulting from mechanical
      transformation or translation of a Source form, including but
      not limited to compiled object code, generated documentation,
      and conversions to other media types.

      "Work" shall mean the work of authorship, whether in Source or
      Object form, made available under the License, as indicated by a
      copyright notice that is included in or attached to the work
      (an example is provided in the Appendix below).

      "Derivative Works" shall mean any work, whether in Source or Object
      form, that is based on (or derived from) the Work and for which the
      editorial revisions, annotations, elaborations, or other modifications
      represent, as a whole, an original work of authorship. For the purposes
      of this License, Derivative Works shall not include works that remain
      separable from, or merely link (or bind by name) to the interfaces of,
      the Work and Derivative Works thereof.

      "Contribution" shall mean any work of authorship, including
      the original version of the Work and any modifications or additions
      to that Work or Derivative Works thereof, that is intentionally
      submitted to Licensor for inclusion in the Work by the copyright owner
      or by an individual or Legal Entity authorized to submit on behalf of
      the copyright owner. For the purposes of this definition, "submitted"
      means any form of electronic, verbal, or written communication sent
      to the Licensor or its representatives, including but not limited to
      communication on electronic mailing lists, source code control systems,
      and issue tracking systems that are managed by, or on behalf of, the
      Licensor for the purpose of discussing and improving the Work, but
      excluding communication that is conspicuously marked or otherwise
      designated in writing by the copyright owner as "Not a Contribution."

      "Contributor" shall mean Licensor and any individual or Legal Entity
      on behalf of whom a Contribution has been received by Licensor and
      subsequently incorporated within the Work.

   2. Grant of Copyright License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      copyright license to reproduce, prepare Derivative Works of,
      publicly display, publicly perform, sublicense, and distribute the
      Work and such Derivative Works in Source or Object form.

   3. Grant of Patent License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      (except as stated in this section) patent license to make, have made,
      use, offer to sell, sell, import, and otherwise transfer the Work,
      where such license applies only to those patent claims licensable
      by such Contributor that are necessarily infringed by their
      Contribution(s) alone or by combination of their Contribution(s)
      with the Work to which such Contribution(s) was submitted. If You
      institute patent litigation against any entity (including a
      cross-claim or counterclaim in a lawsuit) alleging that the Work
      or a Contribution incorporated within the Work constitutes direct
      or contributory patent infringement, then any patent licenses
      granted to You under this License for that Work shall terminate
      as of the date such litigation is filed.

   4. Redistribution. You may reproduce and distribute copies of the
      Work or Derivative Works thereof in any medium, with or without
      modifications, and in Source or Object form, provided that You
      meet the following conditions:

      (a) You must give any other recipients of the Work or
          Derivative Works a copy of this License; and

      (b) You must cause any modified files to carry prominent notices
          stating that You changed the files; and

      (c) You must retain, in the Source form of any Derivative Works
          that You distribute, all copyright, patent, trademark, and
          attribution notices from the Source form of the Work,
          excluding those notices that do not pertain to any part of
          the Derivative Works; and

      (d) If the Work includes a "NOTICE" text file as part of its
          distribution, then any Derivative Works that You distribute must
          include a readable copy of the attribution notices contained
          within such NOTICE file, excluding those notices that do not
          pertain to any part of the Derivative Works, in at least one
          of the following places: within a NOTICE text file distributed
          as part of the Derivative Works; within the Source form or
          documentation, if provided along with the Derivative Works; or,
          within a display generated by the Derivative Works, if and
          wherever such third-party notices normally appear. The contents
          of the NOTICE file are for informational purposes only and
          do not modify the License. You may add Your own attribution
          notices within Derivative Works that You distribute, alongside
          or as an addendum to the NOTICE text from the Work, provided
          that such additional attribution notices cannot be construed
          as modifying the License.

      You may add Your own copyright statement to Your modifications and
      may provide additional or different license terms and conditions
      for use, reproduction, or distribution of Your modifications, or
      for any such Derivative Works as a whole, provided Your use,
      reproduction, and distribution of the Work otherwise complies with
      the conditions stated in this License.

   5. Submission of Contributions. Unless You explicitly state otherwise,
      any Contribution intentionally submitted for inclusion in the Work
      by You to the Licensor shall be under the terms and conditions of
      this License, without any additional terms or conditions.
      Notwithstanding the above, nothing herein shall supersede or modify
      the terms of any separate license agreement you may have executed
      with Licensor regarding such Contributions.

   6. Trademarks. This License does not grant permission to use the trade
      names, trademarks, service marks, or product names of the Licensor,
      except as required for reasonable and customary use in describing the
      origin of the Work and reproducing the content of the NOTICE file.

   7. Disclaimer of Warranty. Unless required by applicable law or
      agreed to in writing, Licensor provides the Work (and each
      Contributor provides its Contributions) on an "AS IS" BASIS,
      WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or
      implied, including, without limitation, any warranties or conditions
      of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A
      PARTICULAR PURPOSE. You are solely responsible for determining the
      appropriateness of using or redistributing the Work and assume any
      risks associated with Your exercise of permissions under this License.

   8. Limitation of Liability. In no event and under no legal theory,
      whether in tort (including negligence), contract, or otherwise,
      unless required by applicable law (such as deliberate and grossly
      negligent acts) or agreed to in writing, shall any Contributor be
      liable to You for damages, including any direct, indirect, special,
      incidental, or consequential damages of any character arising as a
      result of this License or out of the use or inability to use the
      Work (including but not limited to damages for loss of goodwill,
      work stoppage, computer failure or malfunction, or any and all
      other commercial damages or losses), even if such Contributor
      has been advised of the possibility of such damages.

   9. Accepting Warranty or Additional Liability. While redistributing
      the Work or Derivative Works thereof, You may choose to offer,
      and charge a fee for, acceptance of support, warranty, indemnity,
      or other liability obligations and/or rights consistent with this
      License. However, in accepting such obligations, You may act only
      on Your own behalf and on Your sole responsibility, not on behalf
      of any other Contributor, and only if You agree to indemnify,
      defend, and hold each Contributor harmless for any liability
      incurred by, or claims asserted against, such Contributor by reason
      of your accepting any such warranty or additional liability.

   END OF TERMS AND CONDITIONS

   APPENDIX: How to apply the Apache License to your work.

      To apply the Apache License to your work, attach the following
      boilerplate notice, with the fields enclosed by brackets "[]"
      replaced with your own identifying information. (Don't include
      the brackets!)  The text should be enclosed in the appropriate
      comment syntax for the file format. We also recommend that a
      file or class name and description of purpose be included on the
      same "printed page" as the copyright notice for easier
      identification within third-party archives.

   Copyright [yyyy] [name of copyright owner]

   Licensed under the Apache License, Version 2.0 (the "License");
   you may not use this file except in compliance with the License.
   You may obtain a copy of the License at

       http://www.apache.org/licenses/LICENSE-2.0

   Unless required by applicable law or agreed to in writing, software
   distributed under the License is distributed on an "AS IS" BASIS,
   WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
   See the License for the specific language governing permissions and
   limitations under the License.
````

### rustix-1.1.7

````text
Short version for non-lawyers:

`rustix` is triple-licensed under Apache 2.0 with the LLVM Exception,
Apache 2.0, and MIT terms.


Longer version:

Copyrights in the `rustix` project are retained by their contributors.
No copyright assignment is required to contribute to the `rustix`
project.

Some files include code derived from Rust's `libstd`; see the comments in
the code for details.

Except as otherwise noted (below and/or in individual files), `rustix`
is licensed under:

 - the Apache License, Version 2.0, with the LLVM Exception
   <LICENSE-Apache-2.0_WITH_LLVM-exception> or
   <http://llvm.org/foundation/relicensing/LICENSE.txt>
 - the Apache License, Version 2.0
   <LICENSE-APACHE> or
   <http://www.apache.org/licenses/LICENSE-2.0>,
 - or the MIT license
   <LICENSE-MIT> or
   <http://opensource.org/licenses/MIT>,

at your option.
````

### rustls-webpki-0.103.17

````text
Except as otherwise noted, this project is licensed under the following
(ISC-style) terms:

Copyright 2015 Brian Smith.

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHORS DISCLAIM ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHORS BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.

The files under third-party/chromium are licensed as described in
third-party/chromium/LICENSE.
````

### simdutf8-0.1.5

````text
MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

### subtle-2.6.1

````text
Copyright (c) 2016-2017 Isis Agora Lovecruft, Henry de Valence. All rights reserved.
Copyright (c) 2016-2024 Isis Agora Lovecruft. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

1. Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its
contributors may be used to endorse or promote products derived from
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS
IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED
TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A
PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED
TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR
PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
````

### typenum-1.20.1

````text
MIT OR Apache-2.0
````

### untrusted-0.9.0

````text
// Copyright 2015-2016 Brian Smith.
//
// Permission to use, copy, modify, and/or distribute this software for any
// purpose with or without fee is hereby granted, provided that the above
// copyright notice and this permission notice appear in all copies.
//
// THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHORS DISCLAIM ALL WARRANTIES
// WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
// MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHORS BE LIABLE FOR
// ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
// WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
// ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
// OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
````

### webpki-roots-1.0.12

````text
# Community Data License Agreement - Permissive - Version 2.0

This is the Community Data License Agreement - Permissive, Version
2.0 (the "agreement"). Data Provider(s) and Data Recipient(s) agree
as follows:

## 1. Provision of the Data

1.1. A Data Recipient may use, modify, and share the Data made
available by Data Provider(s) under this agreement if that Data
Recipient follows the terms of this agreement.

1.2. This agreement does not impose any restriction on a Data
Recipient's use, modification, or sharing of any portions of the
Data that are in the public domain or that may be used, modified,
or shared under any other legal exception or limitation.

## 2. Conditions for Sharing Data

2.1. A Data Recipient may share Data, with or without modifications, so
long as the Data Recipient makes available the text of this agreement
with the shared Data.

## 3. No Restrictions on Results

3.1. This agreement does not impose any restriction or obligations
with respect to the use, modification, or sharing of Results.

## 4. No Warranty; Limitation of Liability

4.1. All Data Recipients receive the Data subject to the following
terms:

THE DATA IS PROVIDED ON AN "AS IS" BASIS, WITHOUT REPRESENTATIONS,
WARRANTIES OR CONDITIONS OF ANY KIND, EITHER EXPRESS OR IMPLIED
INCLUDING, WITHOUT LIMITATION, ANY WARRANTIES OR CONDITIONS OF TITLE,
NON-INFRINGEMENT, MERCHANTABILITY OR FITNESS FOR A PARTICULAR PURPOSE.

NO DATA PROVIDER SHALL HAVE ANY LIABILITY FOR ANY DIRECT, INDIRECT,
INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING
WITHOUT LIMITATION LOST PROFITS), HOWEVER CAUSED AND ON ANY THEORY OF
LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE DATA OR RESULTS,
EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGES.

## 5. Definitions

5.1. "Data" means the material received by a Data Recipient under
this agreement.

5.2. "Data Provider" means any person who is the source of Data
provided under this agreement and in reliance on a Data Recipient's
agreement to its terms.

5.3. "Data Recipient" means any person who receives Data directly
or indirectly from a Data Provider and agrees to the terms of this
agreement.

5.4. "Results" means any outcome obtained by computational analysis
of Data, including for example machine learning models and models'
insights.
````

### winnow-1.0.5

````text
Permission is hereby granted, free of charge, to any person obtaining
a copy of this software and associated documentation files (the
"Software"), to deal in the Software without restriction, including
without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to
permit persons to whom the Software is furnished to do so, subject to
the following conditions:

The above copyright notice and this permission notice shall be
included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE
LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION
WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
````

### zlib-rs-0.6.10

````text
(C) 2024 Trifecta Tech Foundation

This software is provided 'as-is', without any express or implied
warranty. In no event will the authors be held liable for any damages
arising from the use of this software.

Permission is granted to anyone to use this software for any purpose,
including commercial applications, and to alter it and redistribute it
freely, subject to the following restrictions:

1. The origin of this software must not be misrepresented; you must not
   claim that you wrote the original software. If you use this software
   in a product, an acknowledgment in the product documentation would be
   appreciated but is not required.

2. Altered source versions must be plainly marked as such, and must not be
   misrepresented as being the original software.

3. This notice may not be removed or altered from any source distribution.
````

### musl

````text
musl as a whole is licensed under the following standard MIT license:

----------------------------------------------------------------------
Copyright © 2005-2020 Rich Felker, et al.

Permission is hereby granted, free of charge, to any person obtaining
a copy of this software and associated documentation files (the
"Software"), to deal in the Software without restriction, including
without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to
permit persons to whom the Software is furnished to do so, subject to
the following conditions:

The above copyright notice and this permission notice shall be
included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT,
TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
----------------------------------------------------------------------

Authors/contributors include:

A. Wilcox
Ada Worcester
Alex Dowad
Alex Suykov
Alexander Monakov
Andre McCurdy
Andrew Kelley
Anthony G. Basile
Aric Belsito
Arvid Picciani
Bartosz Brachaczek
Benjamin Peterson
Bobby Bingham
Boris Brezillon
Brent Cook
Chris Spiegel
Clément Vasseur
Daniel Micay
Daniel Sabogal
Daurnimator
David Carlier
David Edelsohn
Denys Vlasenko
Dmitry Ivanov
Dmitry V. Levin
Drew DeVault
Emil Renner Berthing
Fangrui Song
Felix Fietkau
Felix Janda
Gianluca Anzolin
Hauke Mehrtens
He X
Hiltjo Posthuma
Isaac Dunham
Jaydeep Patil
Jens Gustedt
Jeremy Huntwork
Jo-Philipp Wich
Joakim Sindholt
John Spencer
Julien Ramseier
Justin Cormack
Kaarle Ritvanen
Khem Raj
Kylie McClain
Leah Neukirchen
Luca Barbato
Luka Perkov
M Farkas-Dyck (Strake)
Mahesh Bodapati
Markus Wichmann
Masanori Ogino
Michael Clark
Michael Forney
Mikhail Kremnyov
Natanael Copa
Nicholas J. Kain
orc
Pascal Cuoq
Patrick Oppenlander
Petr Hosek
Petr Skocik
Pierre Carrier
Reini Urban
Rich Felker
Richard Pennington
Ryan Fairfax
Samuel Holland
Segev Finer
Shiz
sin
Solar Designer
Stefan Kristiansson
Stefan O'Rear
Szabolcs Nagy
Timo Teräs
Trutz Behn
Valentin Ochs
Will Dietz
William Haddon
William Pitcock

Portions of this software are derived from third-party works licensed
under terms compatible with the above MIT license:

The TRE regular expression implementation (src/regex/reg* and
src/regex/tre*) is Copyright © 2001-2008 Ville Laurikari and licensed
under a 2-clause BSD license (license text in the source files). The
included version has been heavily modified by Rich Felker in 2012, in
the interests of size, simplicity, and namespace cleanliness.

Much of the math library code (src/math/* and src/complex/*) is
Copyright © 1993,2004 Sun Microsystems or
Copyright © 2003-2011 David Schultz or
Copyright © 2003-2009 Steven G. Kargl or
Copyright © 2003-2009 Bruce D. Evans or
Copyright © 2008 Stephen L. Moshier or
Copyright © 2017-2018 Arm Limited
and labelled as such in comments in the individual source files. All
have been licensed under extremely permissive terms.

The ARM memcpy code (src/string/arm/memcpy.S) is Copyright © 2008
The Android Open Source Project and is licensed under a two-clause BSD
license. It was taken from Bionic libc, used on Android.

The AArch64 memcpy and memset code (src/string/aarch64/*) are
Copyright © 1999-2019, Arm Limited.

The implementation of DES for crypt (src/crypt/crypt_des.c) is
Copyright © 1994 David Burren. It is licensed under a BSD license.

The implementation of blowfish crypt (src/crypt/crypt_blowfish.c) was
originally written by Solar Designer and placed into the public
domain. The code also comes with a fallback permissive license for use
in jurisdictions that may not recognize the public domain.

The smoothsort implementation (src/stdlib/qsort.c) is Copyright © 2011
Valentin Ochs and is licensed under an MIT-style license.

The x86_64 port was written by Nicholas J. Kain and is licensed under
the standard MIT terms.

The mips and microblaze ports were originally written by Richard
Pennington for use in the ellcc project. The original code was adapted
by Rich Felker for build system and code conventions during upstream
integration. It is licensed under the standard MIT terms.

The mips64 port was contributed by Imagination Technologies and is
licensed under the standard MIT terms.

The powerpc port was also originally written by Richard Pennington,
and later supplemented and integrated by John Spencer. It is licensed
under the standard MIT terms.

All other files which have no copyright comments are original works
produced specifically for use as part of this library, written either
by Rich Felker, the main author of the library, or by one or more
contibutors listed above. Details on authorship of individual files
can be found in the git version control history of the project. The
omission of copyright and license comments in each file is in the
interest of source tree size.

In addition, permission is hereby granted for all public header files
(include/* and arch/*/bits/*) and crt files intended to be linked into
applications (crt/*, ldso/dlstart.c, and arch/*/crt_arch.h) to omit
the copyright notice and permission notice otherwise required by the
license, and to use these files without any requirement of
attribution. These files include substantial contributions from:

Bobby Bingham
John Spencer
Nicholas J. Kain
Rich Felker
Richard Pennington
Stefan Kristiansson
Szabolcs Nagy

all of whom have explicitly granted such permission.

This file previously contained text expressing a belief that most of
the files covered by the above exception were sufficiently trivial not
to be subject to copyright, resulting in confusion over whether it
negated the permissions granted in the license. In the spirit of
permissive licensing, and of not having licensing issues being an
obstacle to adoption, that text has been removed.
````
