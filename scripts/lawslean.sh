#!/usr/bin/env bash
set -euo pipefail

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

usage() {
  printf '%s\n' \
    'Usage: scripts/lawslean.sh <test|build|verify|lex> [arguments...]' \
    '  test                 Run the Rust test suite' \
    '  build                Build the release binary' \
    '  verify [arguments]   Run lawslean verify with the supplied arguments' \
    '  lex [arguments]      Run lawslean lex with the supplied arguments'
}

if (($# == 0)); then
  usage >&2
  exit 2
fi

command="$1"
shift
case "$command" in
  test)
    cargo test --locked "$@"
    ;;
  build)
    cargo build --release --locked "$@"
    ;;
  verify)
    cargo run --release --locked -- verify "$@"
    ;;
  lex)
    cargo run --release --locked -- lex "$@"
    ;;
  -h|--help|help)
    usage
    ;;
  *)
    printf 'Unknown command: %s\n' "$command" >&2
    usage >&2
    exit 2
    ;;
esac
