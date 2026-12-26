#/usr/bin/bash
set -e
SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" &> /dev/null && pwd)"
CC_WRAPPER=""
command -v ccache >/dev/null 2>&1 && CC_WRAPPER="ccache"
$CC_WRAPPER cc -o "${SCRIPT_DIR}/fear-bench.x" -std=c89 -Wall -Wextra -Werror -pedantic "${SCRIPT_DIR}/fear-bench.c"
"${SCRIPT_DIR}/fear-bench.x" "$@"
