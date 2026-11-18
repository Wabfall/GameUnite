#!/usr/bin/env bash
# The Linux part of a local release (scripts/release-local.mjs --platform linux) from a machine
# without Linux: builds the AppImage in the gameunite-linux-release image (x86_64, Ubuntu 22.04,
# see linux-release.Dockerfile) and uploads it like the other platforms.
#
#   scripts/docker/linux-release.sh <tag> [release-local.mjs options, e.g. --dry-run]
#
# Builds the commit checked out here (a fresh clone of it in the container: the host's
# node_modules and target/ are left alone). Uses the same environment variables as
# release-local.mjs; TAURI_SIGNING_PRIVATE_KEY may be a path on this machine. The GitHub token
# comes from GH_TOKEN or `gh auth token`. Cargo's cache stays in the Docker volume
# gu-linux-release between runs. The files land in target/release-local/<tag>/linux/.
set -euo pipefail

if [[ $# -lt 1 ]]; then
  echo "usage: scripts/docker/linux-release.sh <tag> [release-local.mjs options]" >&2
  exit 2
fi
tag=$1
shift

root=$(git rev-parse --show-toplevel)
image=gameunite-linux-release
if ! docker image inspect "$image" >/dev/null 2>&1; then
  docker build --platform linux/amd64 -t "$image" -f "$root/scripts/docker/linux-release.Dockerfile" "$root/scripts/docker"
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git -C "$root" bundle create "$tmp/repo.bundle" --all 2>/dev/null
commit=$(git -C "$root" rev-parse HEAD)
origin=$(git -C "$root" remote get-url origin)
out="$root/target/release-local/$tag"
mkdir -p "$out"

if [[ -n "${TAURI_SIGNING_PRIVATE_KEY:-}" && -f "$TAURI_SIGNING_PRIVATE_KEY" ]]; then
  TAURI_SIGNING_PRIVATE_KEY=$(cat "$TAURI_SIGNING_PRIVATE_KEY")
  export TAURI_SIGNING_PRIVATE_KEY
fi
if [[ -z "${GH_TOKEN:-}" ]] && command -v gh >/dev/null 2>&1; then
  GH_TOKEN=$(gh auth token 2>/dev/null || true)
fi
export GH_TOKEN

docker run --rm --init --platform linux/amd64 \
  -v gu-linux-release:/work \
  -v gu-linux-release-rustup:/root/.rustup \
  -v gu-linux-release-cargo:/root/.cargo/registry \
  -v "$tmp:/bundle:ro" \
  -v "$out:/out" \
  -e TAURI_SIGNING_PRIVATE_KEY -e TAURI_SIGNING_PRIVATE_KEY_PASSWORD \
  -e GU_SS_DEVID -e GU_SS_DEVPASSWORD -e GH_TOKEN \
  -e TAG="$tag" -e COMMIT="$commit" -e ORIGIN="$origin" \
  "$image" bash -euo pipefail -c '
    rm -rf /work/src
    git clone -q /bundle/repo.bundle /work/src
    cd /work/src
    git -c advice.detachedHead=false checkout -q "$COMMIT"
    git remote set-url origin "$ORIGIN"
    if [[ -n "${GH_TOKEN:-}" ]]; then gh auth setup-git; fi
    git submodule update --init -q
    status=0
    node scripts/release-local.mjs "$TAG" --platform linux "$@" || status=$?
    if [[ -d "/work/target/release-local/$TAG/linux" ]]; then
      rm -rf /out/linux && cp -r "/work/target/release-local/$TAG/linux" /out/linux
    fi
    exit $status
  ' bash "$@"
echo "AppImage and its signature: $out/linux"
