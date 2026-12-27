#!/usr/bin/env bash

set -Eeuo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT_DIR"

GREEN='\033[0;32m'
RED='\033[0;31m'
CYAN='\033[0;36m'
YELLOW='\033[0;33m'
RESET='\033[0m'

BACKEND="all"
MODE="all"
LLVM_VERSION="22-1"

usage() {
    cat <<EOF
Usage: ./run.sh [options]

Options:
  --backend=NAME   Backend: all, cranelift, llvm, forge (default: all)
  --mode=NAME      Mode: all, test, jit (default: all)
  --llvm=VERSION   LLVM version (default: 22-1)
  -h, --help       Show this help

Examples:
  ./run.sh
  ./run.sh --backend=cranelift
  ./run.sh --backend=llvm --llvm=22-1
  ./run.sh --backend=llvm --llvm=20-1
  ./run.sh --mode=test
  ./run.sh --mode=jit --backend=llvm
EOF
}

tracing() {
    echo -e "${CYAN}==>${RESET} $1"
}

success() {
    echo -e "${GREEN}✓${RESET} $1"
}

fail() {
    echo -e "${RED}✗${RESET} $1"
}

run_step() {
    local name="$1"
    shift

    tracing "$name"

    if "$@"; then
        success "$name"
    else
        fail "$name"
        exit 1
    fi
}


LLVM_FEATURE="fear-compiler-api/llvm${LLVM_VERSION}"
FORGE_FEATURE="fear-compiler-api/forge"

FEARC_CRANELIFT="cargo run --bin fearc --quiet --"
FEARJIT_CRANELIFT="cargo run --bin fear-jit --quiet --"

FEARC_LLVM="cargo run --bin fearc --quiet --features ${LLVM_FEATURE} --"
FEARJIT_LLVM="cargo run --bin fear-jit --quiet --features ${LLVM_FEATURE} --"

FEARC_FORGE="cargo run --bin fearc --quiet --features ${FORGE_FEATURE} --"
FEARJIT_FORGE="cargo run --bin fear-jit --quiet --features ${FORGE_FEATURE} --"

clean_objects() {
    rm -rf *.o
}

run_cranelift() {
    if [[ "$MODE" == "all" || "$MODE" == "test" ]]; then
        clean_objects
        run_step "Cranelift: Tests" \
            make test FEARC="$FEARC_CRANELIFT" -j$(nproc)
    fi

    if [[ "$MODE" == "all" || "$MODE" == "jit" ]]; then
        run_step "Cranelift: JIT Tests" \
            make jit-test FEARJIT="$FEARJIT_CRANELIFT" -j$(nproc)
    fi
}

run_llvm() {
    if [[ "$MODE" == "all" || "$MODE" == "test" ]]; then
        clean_objects
        run_step "LLVM ${LLVM_VERSION}: Tests" \
            make test FEARC="$FEARC_LLVM" BACKEND=llvm -j$(nproc)
    fi

    if [[ "$MODE" == "all" || "$MODE" == "jit" ]]; then
        run_step "LLVM ${LLVM_VERSION}: JIT Tests" \
            make jit-test FEARJIT="$FEARJIT_LLVM" BACKEND=llvm -j$(nproc)
    fi
}

run_forge() {
	if [[ "$MODE" == "all" || "$MODE" == "test" ]]; then
        clean_objects
        run_step "Forge: Tests" \
            make test FEARC="$FEARC_FORGE" BACKEND=forge -j$(nproc)
	fi
}


while [[ $# -gt 0 ]]; do
    case "$1" in
        --backend=*)
            BACKEND="${1#*=}"
            ;;
        --mode=*)
            MODE="${1#*=}"
            ;;
        --llvm=*)
            LLVM_VERSION="${1#*=}"
            ;;
        --backend|--mode|--llvm)
            option="$1"
            shift
            [[ $# -gt 0 ]] || {
                echo -e "${RED}Missing value for ${option}${RESET}"
                exit 1
            }
            case "$option" in
                --backend) BACKEND="$1" ;;
                --mode) MODE="$1" ;;
                --llvm) LLVM_VERSION="$1" ;;
            esac
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo -e "${RED}Unknown argument: $1${RESET}"
            usage
            exit 1
            ;;
    esac
    shift
done

case "$BACKEND" in
    all|cranelift|llvm|forge) ;;
    *)
        echo -e "${RED}Invalid backend: $BACKEND${RESET}"
        exit 1
        ;;
esac

case "$MODE" in
    all|test|jit) ;;
    *)
        echo -e "${RED}Invalid mode: $MODE${RESET}"
        exit 1
        ;;
esac

if [[ ! "$LLVM_VERSION" =~ ^[0-9]+-[0-9]+$ ]]; then
    echo -e "${RED}Invalid LLVM version: $LLVM_VERSION${RESET}"
    exit 1
fi

START_TIME=$SECONDS

tracing "Backend: $BACKEND"
tracing "Mode: $MODE"

if [[ "$BACKEND" == "all" || "$BACKEND" == "llvm" ]]; then
    tracing "LLVM version: $LLVM_VERSION"
fi

case "$BACKEND" in
    all)
        run_cranelift
        run_llvm
				run_forge
        ;;
    cranelift)
        run_cranelift
        ;;
    llvm)
        run_llvm
				;;
		forge)
				run_forge
        ;;
esac

ELAPSED=$((SECONDS - START_TIME))

echo
echo -e "${GREEN}All tests passed!${RESET}"
echo -e "Time: ${YELLOW}${ELAPSED}s${RESET}"
