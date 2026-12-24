# The program as a container, for machines where Wings runs in Docker. See docs/machine.md.
#   docker build --build-arg PROGRAM=byteprint-node-x86_64 -t byteprint-node -f Dockerfile <folder with the program>
FROM restic/restic:0.18.1@sha256:39d9072fb5651c80d75c7a811612eb60b4c06b32ffe87c2e9f3c7222e1797e76 AS restic
FROM alpine:3.25.1@sha256:deacde40308b959536d03736c06b3d40e090189155a25fe244ec5c606cf9dc2e
RUN apk add --no-cache git ca-certificates
COPY --from=restic /usr/bin/restic /usr/local/lib/byteprint-node/restic
ARG PROGRAM=byteprint-node-x86_64
COPY --chmod=755 ${PROGRAM} /usr/local/lib/byteprint-node/byteprint-node
ENTRYPOINT ["/usr/local/lib/byteprint-node/byteprint-node"]
CMD ["run"]
