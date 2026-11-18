#!/usr/bin/env bash
# Replaces each AppImage given by a small script running its extracted contents. An AppImage reads
# its own payload through /proc/self/exe, which points to the emulator when Docker runs x86_64 on
# an Apple Silicon Mac: linuxdeploy and its AppImage plugin cannot start there (linux-release.Dockerfile).
set -euo pipefail
for img in "$@"; do
  [[ -f "$img" ]] || continue
  img=$(realpath "$img") # the wrapper runs from any folder
  head -c 4 "$img" | grep -q 'ELF' || continue
  dir="$img.d"
  rm -rf "$dir"
  # The squashfs image starts where the ELF runtime ends: its section headers come last.
  off=$(node -e 'const b=require("fs").readFileSync(process.argv[1]);console.log(Number(b.readBigUInt64LE(0x28))+b.readUInt16LE(0x3a)*b.readUInt16LE(0x3c))' "$img")
  unsquashfs -q -n -o "$off" -d "$dir" "$img" >/dev/null
  # The AppImage runtime's own options (--appimage-extract-and-run…) mean nothing to the tool.
  # Tauri zeroes bytes 8 to 10 of the file before running it (the AppImage magic, in an ELF's
  # padding): the interpreter must end before them, hence /gu/sh and three spaces.
  cat > "$img.new" <<WRAP
#!/gu/sh   
for a in "\$@"; do shift; case "\$a" in --appimage-*) ;; *) set -- "\$@" "\$a" ;; esac; done
# The AppImage runtime let linuxdeploy find its plugins next to it: so does PATH.
PATH="\${0%/*}:\$PATH"; export PATH
exec "$dir/AppRun" "\$@"
WRAP
  chmod +x "$img.new"
  # A new file, not the old one rewritten in place (an overlay file just run reads truncated).
  mv -f "$img.new" "$img"
  echo "unwrapped $(basename "$img")"
done
