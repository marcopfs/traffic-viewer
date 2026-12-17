# Debian 12 build image: the resulting .deb installs on Debian 12 and 13.
FROM rust:1.75-bookworm
RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential debhelper \
    && rm -rf /var/lib/apt/lists/*
