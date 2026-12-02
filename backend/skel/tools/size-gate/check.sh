#!/bin/sh
# usage: check.sh <file> <max_bytes>  (Rust .so <= 6 MB; APK budgets per plan I-P15)
s=$(stat -c %s "$1"); [ "$s" -le "$2" ] || { echo "size gate FAIL: $1 $s > $2"; exit 1; }; echo "ok $s"
