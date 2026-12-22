#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -ne 3 ]; then
  echo "usage: source-tar.sh <repository> <commit> <version>" >&2
  exit 2
fi

git -C "$1" -c tar.umask=0022 archive --format=tar --prefix="playdqmj1-core-$3/" "$2"
