# The Linux release build (AppImage) on any machine with Docker, x86_64, on the same base as
# release.yml's `linux-appimage` job: Ubuntu 22.04, the oldest with WebKitGTK 4.1, so the
# AppImage also runs on older distributions and SteamOS. On an Apple Silicon Mac, Docker
# runs it under x86_64 emulation (slow, but the result is the real x86_64 AppImage).
#
#   docker build --platform linux/amd64 -t gameunite-linux-release -f scripts/docker/linux-release.Dockerfile scripts/docker
#   scripts/docker/linux-release.sh <tag> [release-local.mjs options]
FROM ubuntu:22.04

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
      ca-certificates curl git gnupg build-essential pkg-config file xdg-utils \
      libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libudev-dev libdbus-1-dev \
      libssl-dev libfuse2 squashfs-tools \
    && rm -rf /var/lib/apt/lists/*

# Node 24 (as release.yml) and the GitHub CLI (uploads to the release).
RUN curl -fsSL https://deb.nodesource.com/setup_24.x | bash - \
    && curl -fsSL https://cli.github.com/packages/githubcli-archive-keyring.gpg \
         -o /usr/share/keyrings/githubcli-archive-keyring.gpg \
    && echo "deb [arch=amd64 signed-by=/usr/share/keyrings/githubcli-archive-keyring.gpg] https://cli.github.com/packages stable main" \
         > /etc/apt/sources.list.d/github-cli.list \
    && apt-get update && apt-get install -y --no-install-recommends nodejs gh \
    && rm -rf /var/lib/apt/lists/*

# Rust: rustup only; the toolchain of rust-toolchain.toml is installed on the first build.
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none
ENV PATH=/root/.cargo/bin:$PATH \
    # linuxdeploy is itself an AppImage: no FUSE in a container, so it extracts itself.
    APPIMAGE_EXTRACT_AND_RUN=1 \
    CARGO_TARGET_DIR=/work/target

# The AppImage tools Tauri downloads into ~/.cache/tauri, fetched here and unpacked: under x86_64
# emulation an AppImage cannot start (appimage-unwrap.sh). The names are those of the Tauri CLI in
# package-lock.json; after a Tauri update that changes them, Tauri downloads the new ones and the
# AppImage step fails: update the three URLs below.
COPY appimage-unwrap.sh /usr/local/bin/appimage-unwrap
RUN mkdir -p /gu /root/.cache/tauri && ln -s /bin/sh /gu/sh \
    && cd /root/.cache/tauri \
    && curl -fsSL -o AppRun-x86_64 https://github.com/tauri-apps/binary-releases/releases/download/apprun-old/AppRun-x86_64 \
    && curl -fsSL -o linuxdeploy-07333c6-x86_64.AppImage https://github.com/tauri-apps/binary-releases/releases/download/linuxdeploy-07333c6/linuxdeploy-x86_64.AppImage \
    && curl -fsSL -o linuxdeploy-plugin-appimage.AppImage https://github.com/linuxdeploy/linuxdeploy-plugin-appimage/releases/download/continuous/linuxdeploy-plugin-appimage-x86_64.AppImage \
    && chmod +x AppRun-x86_64 ./*.AppImage \
    && appimage-unwrap ./*.AppImage

WORKDIR /work
