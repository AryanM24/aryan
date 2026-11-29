#!/usr/bin/env bash
# Build and time every benchmark (best of 3). Run from the repo root or bench/.
set -e
cd "$(dirname "$0")"
ARYAN=${ARYAN:-../target/release/aryan}
OUT=$(mktemp -d)

best() { # best wall time (seconds) of 3 runs of "$@"
  local b=999999 t
  for _ in 1 2 3; do
    local s=$(date +%s.%N)
    "$@" > /dev/null
    local e=$(date +%s.%N)
    t=$(echo "$e - $s" | bc -l)
    if (( $(echo "$t < $b" | bc -l) )); then b=$t; fi
  done
  printf "%.2f" "$b"
}

for b in fib primes dataproc; do
  "$ARYAN" build $b.aryan -o "$OUT/$b-ary" >/dev/null
  rustc -C opt-level=3 -o "$OUT/$b-rs" $b.rs 2>/dev/null
done

printf "%-10s %10s %10s %10s\n" benchmark aryan rust python
for b in fib primes dataproc; do
  a=$(best "$OUT/$b-ary")
  r=$(best "$OUT/$b-rs")
  p=$(best python3 $b.py)
  printf "%-10s %9ss %9ss %9ss\n" $b "$a" "$r" "$p"
done
rm -rf "$OUT"
