#!/usr/bin/env sh
set -eu
if [ "$#" -lt 1 ]; then
  echo "Usage: ./render.sh build.litematic [output-directory]" >&2
  exit 2
fi
cargo run --release -- "$@"
