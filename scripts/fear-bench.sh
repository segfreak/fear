#!/usr/bin/env bash

set -Eeuo pipefail

VERSION="1.4.0"

FEARC="${FEARC:-fearc}"
HYPERFINE="${HYPERFINE:-hyperfine}"
CC="${CC:-cc}"

BENCHMARK=""
LIBRARY="./libsupport.a"
BACKEND_OPT="aggressive"

BACKENDS=(cranelift llvm forge)
STAGES=(execution)

WARMUP=3
RUNS=10

OUTPUT_DIR=""
ARTIFACT_DIR="/tmp"

KEEP_ARTIFACTS=false
SHOW_OUTPUT=false

LINKER_ARGS=()

TEMP_DIR=""

# ---------------------------------------------------------------------------
# Logging
# ---------------------------------------------------------------------------

log() {
    printf 'fear-bench: %s\n' "$*"
}

error() {
    printf 'fear-bench: error: %s\n' "$*" >&2
}

die() {
    error "$*"
    exit 1
}

usage() {
    cat <<EOF
fear-bench $VERSION

Usage:
  fear-bench [OPTIONS] <benchmark>

Options:
  -b, --backends LIST       Backends to benchmark (default: cranelift,llvm,forge)
  --stages LIST             Stages: compilation,linking,execution or all (default: execution)
  -l, --library PATH        Support library (default: ./libsupport.a)
  -O, --backend-opt LEVEL   Backend optimization level (default: aggressive)

  -w, --warmup COUNT        Hyperfine warmup count (default: 3)
  -r, --runs COUNT          Hyperfine run count (default: 10)

  -o, --output DIR          Results directory (optional)
  --artifact-dir DIR        Object and executable directory (default: /tmp)

  --linker PATH             Linker command (default: cc)
  --linker-arg ARG          Additional linker argument (repeatable)

  --keep-artifacts          Keep generated artifacts
  --show-output             Show benchmark command output

  --fearc PATH              fearc executable
  --hyperfine PATH          hyperfine executable

  -h, --help                Show this help
  -V, --version             Show version

Examples:
  fear-bench fibonacci.fbm
  fear-bench --stages execution fibonacci.fbm
  fear-bench --stages linking fibonacci.fbm
  fear-bench --stages compilation,linking fibonacci.fbm
  fear-bench --stages all --warmup 20 --runs 100 fibonacci.fbm
  fear-bench --artifact-dir ./build --stages execution fibonacci.fbm
EOF
}

# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------

require_command() {
    command -v "$1" >/dev/null 2>&1 ||
        die "command not found: $1"
}

is_positive_integer() {
    [[ "$1" =~ ^[1-9][0-9]*$ ]]
}

quote_command() {
    local result=""
    local arg

    for arg in "$@"; do
        printf -v arg '%q' "$arg"
        result+="${arg} "
    done

    printf '%s' "${result% }"
}

cleanup() {
    local status=$?

    if [[ -n "$TEMP_DIR" && -d "$TEMP_DIR" ]]; then
        rm -rf "$TEMP_DIR"
    fi

    if [[ "$KEEP_ARTIFACTS" == true ]]; then
        log "Artifacts are stored in: $ARTIFACT_DIR"
    fi

    exit "$status"
}

trap cleanup EXIT

# ---------------------------------------------------------------------------
# Argument parsing
# ---------------------------------------------------------------------------

parse_backends() {
    local input="$1"

    IFS=',' read -r -a BACKENDS <<< "$input"

    ((${#BACKENDS[@]} > 0)) ||
        die "no backends specified"

    local backend
    local -A seen=()

    for backend in "${BACKENDS[@]}"; do
        case "$backend" in
            cranelift|llvm|forge)
                ;;
            *)
                die "unsupported backend: $backend"
                ;;
        esac

        [[ -z "${seen[$backend]+x}" ]] ||
            die "duplicate backend: $backend"

        seen["$backend"]=1
    done
}

parse_stages() {
    local input="$1"

    if [[ "$input" == "all" ]]; then
        STAGES=(compilation linking execution)
        return
    fi

    IFS=',' read -r -a STAGES <<< "$input"

    ((${#STAGES[@]} > 0)) ||
        die "no stages specified"

    local stage
    local -A seen=()

    for stage in "${STAGES[@]}"; do
        case "$stage" in
            compilation|linking|execution)
                ;;
            *)
                die "unsupported stage: $stage"
                ;;
        esac

        [[ -z "${seen[$stage]+x}" ]] ||
            die "duplicate stage: $stage"

        seen["$stage"]=1
    done
}

while (($# > 0)); do
    case "$1" in
        -b|--backends)
            (($# >= 2)) || die "missing argument for $1"
            parse_backends "$2"
            shift 2
            ;;

        --stages)
            (($# >= 2)) || die "missing argument for $1"
            parse_stages "$2"
            shift 2
            ;;

        -l|--library)
            (($# >= 2)) || die "missing argument for $1"
            LIBRARY="$2"
            shift 2
            ;;

        -O|--backend-opt)
            (($# >= 2)) || die "missing argument for $1"
            BACKEND_OPT="$2"
            shift 2
            ;;

        -w|--warmup)
            (($# >= 2)) || die "missing argument for $1"
            WARMUP="$2"
            shift 2
            ;;

        -r|--runs)
            (($# >= 2)) || die "missing argument for $1"
            RUNS="$2"
            shift 2
            ;;

        -o|--output)
            (($# >= 2)) || die "missing argument for $1"
            OUTPUT_DIR="$2"
            shift 2
            ;;

        --artifact-dir)
            (($# >= 2)) || die "missing argument for $1"
            ARTIFACT_DIR="$2"
            shift 2
            ;;

        --linker)
            (($# >= 2)) || die "missing argument for $1"
            CC="$2"
            shift 2
            ;;

        --linker-arg)
            (($# >= 2)) || die "missing argument for $1"
            LINKER_ARGS+=("$2")
            shift 2
            ;;

        --keep-artifacts)
            KEEP_ARTIFACTS=true
            shift
            ;;

        --show-output)
            SHOW_OUTPUT=true
            shift
            ;;

        --fearc)
            (($# >= 2)) || die "missing argument for $1"
            FEARC="$2"
            shift 2
            ;;

        --hyperfine)
            (($# >= 2)) || die "missing argument for $1"
            HYPERFINE="$2"
            shift 2
            ;;

        -h|--help)
            usage
            exit 0
            ;;

        -V|--version)
            printf 'fear-bench %s\n' "$VERSION"
            exit 0
            ;;

        --)
            shift
            break
            ;;

        -*)
            die "unknown option: $1"
            ;;

        *)
            if [[ -z "$BENCHMARK" ]]; then
                BENCHMARK="$1"
            else
                die "unexpected argument: $1"
            fi
            shift
            ;;
    esac
done

if [[ -z "$BENCHMARK" && $# -gt 0 ]]; then
    BENCHMARK="$1"
    shift
fi

[[ -n "$BENCHMARK" ]] ||
    die "missing benchmark file"

[[ -f "$BENCHMARK" ]] ||
    die "benchmark file not found: $BENCHMARK"

is_positive_integer "$WARMUP" ||
    die "warmup must be a positive integer"

is_positive_integer "$RUNS" ||
    die "runs must be a positive integer"

# ---------------------------------------------------------------------------
# Artifact paths
# ---------------------------------------------------------------------------

OBJECTS=()
BINARIES=()

for backend in "${BACKENDS[@]}"; do
    OBJECTS+=("$ARTIFACT_DIR/$backend.o")
    BINARIES+=("$ARTIFACT_DIR/$backend")
done

# ---------------------------------------------------------------------------
# Stage checks
# ---------------------------------------------------------------------------

has_stage() {
    local requested="$1"
    local stage

    for stage in "${STAGES[@]}"; do
        if [[ "$stage" == "$requested" ]]; then
            return 0
        fi
    done

    return 1
}

validate_configuration() {
    if has_stage compilation; then
        require_command "$FEARC"
    fi

    if has_stage linking; then
        require_command "$CC"
    fi

    if has_stage execution; then
        require_command "$CC"
    fi

    if has_stage linking || has_stage execution; then
        [[ -f "$LIBRARY" ]] ||
            die "library not found: $LIBRARY"

        [[ "$LIBRARY" == *.o || "$LIBRARY" == *.a ]] ||
            die "library must be an object file (.o) or archive (.a)"
    fi

    if ((${#STAGES[@]} > 1)); then
        require_command "$HYPERFINE"
    fi

    if has_stage linking || has_stage compilation || has_stage execution; then
        mkdir -p "$ARTIFACT_DIR"
    fi

    if [[ -n "$OUTPUT_DIR" ]]; then
        mkdir -p "$OUTPUT_DIR"
    fi
}

# ---------------------------------------------------------------------------
# Command builders
# ---------------------------------------------------------------------------

build_compilation_command() {
    local backend="$1"
    local object="$2"

    quote_command \
        "$FEARC" \
        --backend "$backend" \
        --backend-opt "$BACKEND_OPT" \
        -o "$object" \
        "$BENCHMARK"
}

build_linking_command() {
    local object="$1"
    local binary="$2"

    quote_command \
        "$CC" \
        "$object" \
        "$LIBRARY" \
        "${LINKER_ARGS[@]}" \
        -o "$binary"
}

# ---------------------------------------------------------------------------
# Hyperfine runner
# ---------------------------------------------------------------------------

run_hyperfine() {
    local stage="$1"
    local output="$OUTPUT_DIR/$stage.json"

    shift

    ((${#commands[@]} > 0)) ||
        die "no commands for stage: $stage"

    local -a args=(
        --warmup "$WARMUP"
        --runs "$RUNS"
    )

    if [[ -n "$OUTPUT_DIR" ]]; then
        args+=(--export-json "$OUTPUT_DIR/$stage.json")
    fi

    if [[ "$SHOW_OUTPUT" == true ]]; then
        args+=(--show-output)
    fi

    log "Benchmarking $stage"

    "$HYPERFINE" "${args[@]}" "${commands[@]}"
}

# ---------------------------------------------------------------------------
# Compilation
# ---------------------------------------------------------------------------

run_compilation() {
    local -a commands=()

    for i in "${!BACKENDS[@]}"; do
        commands+=(
            "$(build_compilation_command \
                "${BACKENDS[$i]}" \
                "${OBJECTS[$i]}")"
        )
    done

    run_hyperfine compilation "${commands[@]}"
}

# ---------------------------------------------------------------------------
# Linking
# ---------------------------------------------------------------------------

run_linking() {
    local -a commands=()

    for i in "${!BACKENDS[@]}"; do
        local object="${OBJECTS[$i]}"

        [[ -f "$object" ]] ||
            die "object file not found: $object (run compilation first)"

        commands+=(
            "$(build_linking_command \
                "$object" \
                "${BINARIES[$i]}")"
        )
    done

    run_hyperfine linking "${commands[@]}"
}

# ---------------------------------------------------------------------------
# Execution preparation
# ---------------------------------------------------------------------------

prepare_execution() {
    local needs_compilation=false
    local needs_linking=false

    for i in "${!BACKENDS[@]}"; do
        [[ -f "${OBJECTS[$i]}" ]] || needs_compilation=true
        [[ -x "${BINARIES[$i]}" ]] || needs_linking=true
    done

    if [[ "$needs_compilation" == true ]]; then
        require_command "$FEARC"

        log "Preparing missing object files"

        for i in "${!BACKENDS[@]}"; do
            local object="${OBJECTS[$i]}"

            if [[ ! -f "$object" ]]; then
                local backend="${BACKENDS[$i]}"

                log "Compiling $backend"

                "$FEARC" \
                    --backend "$backend" \
                    --backend-opt "$BACKEND_OPT" \
                    -o "$object" \
                    "$BENCHMARK"
            fi
        done
    fi

    if [[ "$needs_linking" == true ]]; then
        require_command "$CC"

        [[ -f "$LIBRARY" ]] ||
            die "library not found: $LIBRARY"

        log "Preparing missing executables"

        for i in "${!BACKENDS[@]}"; do
            local object="${OBJECTS[$i]}"
            local binary="${BINARIES[$i]}"

            [[ -f "$object" ]] ||
                die "object file not found: $object"

            if [[ ! -x "$binary" ]]; then
                local backend="${BACKENDS[$i]}"

                log "Linking $backend"

                "$CC" \
                    "$object" \
                    "$LIBRARY" \
                    "${LINKER_ARGS[@]}" \
                    -o "$binary"
            fi
        done
    fi
}

# ---------------------------------------------------------------------------
# Execution
# ---------------------------------------------------------------------------

run_execution() {
    prepare_execution

    local -a commands=()

    for binary in "${BINARIES[@]}"; do
        [[ -x "$binary" ]] ||
            die "executable not found or not executable: $binary"

        commands+=("$(quote_command "$binary")")
    done

    if command -v "$HYPERFINE" >/dev/null 2>&1; then
        run_hyperfine execution "${commands[@]}"
    else
        log "Hyperfine not found; executing once without benchmarking"

        for binary in "${BINARIES[@]}"; do
            log "Executing $binary"
            "$binary"
        done
    fi
}

# ---------------------------------------------------------------------------
# Single-stage execution
# ---------------------------------------------------------------------------

run_single_stage() {
    local stage="${STAGES[0]}"

    case "$stage" in
        compilation)
            log "Running compilation once (without hyperfine)"

            for i in "${!BACKENDS[@]}"; do
                local backend="${BACKENDS[$i]}"
                local object="${OBJECTS[$i]}"

                log "Compiling with $backend"

                "$FEARC" \
                    --backend "$backend" \
                    --backend-opt "$BACKEND_OPT" \
                    -o "$object" \
                    "$BENCHMARK"
            done
            ;;

        linking)
            log "Running linking once (without hyperfine)"

            for i in "${!BACKENDS[@]}"; do
                local backend="${BACKENDS[$i]}"
                local object="${OBJECTS[$i]}"
                local binary="${BINARIES[$i]}"

                [[ -f "$object" ]] ||
                    die "object file not found: $object"

                log "Linking $backend"

                "$CC" \
                    "$object" \
                    "$LIBRARY" \
                    "${LINKER_ARGS[@]}" \
                    -o "$binary"
            done
            ;;

        execution)
            log "Running execution"

            run_execution
            ;;

        *)
            die "unsupported stage: $stage"
            ;;
    esac
}

# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------

main() {
    validate_configuration

    log "Benchmark: $BENCHMARK"
    log "Library: $LIBRARY"
    log "Backend Optimization: $BACKEND_OPT"
    log "Backends: ${BACKENDS[*]}"
    log "Stages: ${STAGES[*]}"
    log "Artifact directory: $ARTIFACT_DIR"
    log "Warmup: $WARMUP"
    log "Runs: $RUNS"

    if ((${#STAGES[@]} == 1)); then
        run_single_stage
        return
    fi

    if has_stage compilation; then
        run_compilation
    fi

    if has_stage linking; then
        run_linking
    fi

    if has_stage execution; then
        run_execution
    fi

    log "Results saved to: $OUTPUT_DIR"
}

main "$@"
