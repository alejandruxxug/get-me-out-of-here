#!/bin/sh
# Links every skill into ~/.claude/skills. Nothing you already have is replaced.
# With --app it also builds the map app and tells you how to open it.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
skills="$HOME/.claude/skills"
mkdir -p "$skills"

for folder in "$root"/skills/*/; do
  folder=${folder%/}
  name=$(basename "$folder")
  if [ "$(readlink "$skills/$name" || true)" = "$folder" ]; then
    continue
  elif [ -e "$skills/$name" ] || [ -L "$skills/$name" ]; then
    echo "skipped $name: you already have one"
  else
    ln -s "$folder" "$skills/$name"
    echo "added   $name"
  fi
done

if [ "${1:-}" = "--app" ]; then
  command -v cargo >/dev/null || { echo "The app needs Rust: https://rustup.rs"; exit 1; }
  (cd "$root/app" && cargo build --release)
  echo "Open the app:    $root/app/target/release/shot-map"
  echo "Give Claude its tools:"
  echo "  claude mcp add --scope user shot-map -- \"$root/app/target/release/shot-map-mcp\""
fi

echo "Done. Tell Claude: get me out of here"
