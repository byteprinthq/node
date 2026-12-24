# Releasing the program

`daemon/build.sh` builds the program for both kinds of machine into `bin/` and writes `bin/SHA256SUMS`. Its first line is `# byteprint-node <version>`. The panel hands out all of
these to the machines, and the installer compares the sum. That finds a broken download. It does not help against somebody who has taken over the panel, or this project.

## A signature is prepared and switched off

`resources/release-key.pub` is empty. As long as it is, nothing is signed and nothing is asked for. It works like the one of `byp`: ECDSA with P-256 and SHA-256, over the exact
bytes of `SHA256SUMS`, as `SHA256SUMS.sig` beside it. With a key

- `byteprint-node update` takes only a release signed with it, of this program, and not older than itself
- the installer checks the same, with `openssl`. But the installer comes from the panel, so this protects only the way there

Nobody is told about a newer release that the panel holds back. The page Node knows only what the panel has.

## Switching it on, once

On your own computer, not in a workflow and not on a server. It may be the key of `byp` or another one.

1. Make the key, with a long password: `openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -aes-256-cbc -out node-release.pem`
2. Write the public half into the source: `openssl pkey -in node-release.pem -pubout -out resources/release-key.pub`, and the same without its first and last line, as one line, into
   `release_key=''` in `resources/install.sh`. A test compares both.
3. Build, then sign: `openssl dgst -sha256 -sign node-release.pem -out bin/SHA256SUMS.sig bin/SHA256SUMS`. `build.sh` deletes an old signature.
4. Keep the key in two places that are not GitHub, and its password somewhere else. Never commit it.

Programs that are installed already have no key in them. They get it with the next update from the page Node, and from then on `byteprint-node update` works.

**Lost or stolen:** make a new key and release. Everybody has to update once with the command of the page Node. If it was stolen, take down what you did not make, and say so on the
project's page.
