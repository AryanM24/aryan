#!/bin/sh
# Build and run the Aryan runtime unit tests with whichever C compiler(s) are available.
# Sanitizers (ASan + UBSan) are used when the toolchain ships their runtimes, otherwise
# the build falls back to a plain one. Leak reports are off: v1 never frees on purpose.
cd "$(dirname "$0")" || exit 1
OUT="${TMPDIR:-/tmp}/aryan_test_runtime.$$"
WARN="-std=gnu11 -Wall -Wextra -Wno-unused-function -Wno-unused-parameter"
SAN="-O1 -g -fsanitize=address,undefined -fno-sanitize-recover=undefined -fno-omit-frame-pointer"
status=0
found=0

run_one() { # run_one <compiler> <label> <flags...>
    cc_=$1; label=$2; shift 2
    echo "== $label =="
    if ! "$cc_" $WARN "$@" test_runtime.c -o "$OUT" -lm; then status=1; return 1; fi
    ASAN_OPTIONS=detect_leaks=0 "$OUT" || status=1
}

for cc in clang gcc cc; do
    command -v "$cc" >/dev/null 2>&1 || continue
    [ "$cc" = cc ] && [ "$found" = 1 ] && continue
    found=1
    # probe whether this compiler can link the sanitizer runtimes
    echo 'int main(void){return 0;}' > "$OUT.probe.c"
    if "$cc" $SAN "$OUT.probe.c" -o "$OUT.probe" >/dev/null 2>&1; then
        run_one "$cc" "$cc sanitized" $SAN
    else
        echo "($cc has no sanitizer runtime here; plain build)"
        run_one "$cc" "$cc -O1 -g" -O1 -g
    fi
    run_one "$cc" "$cc -O2" -O2
done
rm -f "$OUT" "$OUT.probe" "$OUT.probe.c"
[ "$found" = 1 ] || { echo "no C compiler found"; exit 1; }
exit $status
