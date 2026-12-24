# Builds the program for both kinds of machine: zig stands in for the C compiler and linker of arm64. It brings its own
# start of a program, so the one of Rust is left out.
FROM rust:1.89-alpine@sha256:4b800f2e72e04be908e5f634c504c741bd943b763d1d8ad7b096cc340e1b5b46
RUN apk add --no-cache musl-dev zig git && rustup target add aarch64-unknown-linux-musl && rustup component add clippy rustfmt \
 && printf '#!/bin/sh\nfor a do shift; case "$a" in --target=*|*/self-contained/crt*.o|-nostartfiles|-nodefaultlibs) ;; *) set -- "$@" "$a";; esac; done\nexec zig cc -target aarch64-linux-musl "$@"\n' > /usr/local/bin/arm-cc \
 && printf '#!/bin/sh\nexec zig ar "$@"\n' > /usr/local/bin/arm-ar && chmod +x /usr/local/bin/arm-*
ENV CC_aarch64_unknown_linux_musl=arm-cc AR_aarch64_unknown_linux_musl=arm-ar CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=arm-cc ZIG_GLOBAL_CACHE_DIR=/tmp/zig
