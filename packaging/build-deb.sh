#!/bin/sh
# Builds the .deb in a Debian 12 container and writes it to dist/.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
image=traffic-viewer-deb-builder

docker build -t "$image" "$root/packaging"
mkdir -p "$root/dist"
docker run --rm --user "$(id -u):$(id -g)" -e HOME=/tmp \
    -v "$root":/src:ro -v "$root/dist":/out "$image" sh -ec '
        mkdir -p /tmp/build/traffic-viewer
        cd /src
        tar --exclude=./target --exclude=./dist --exclude=./.git -cf - . | tar -xf - -C /tmp/build/traffic-viewer
        cd /tmp/build/traffic-viewer
        dpkg-buildpackage -b -us -uc
        cp ../*.deb /out/
    '
ls -l "$root/dist"
