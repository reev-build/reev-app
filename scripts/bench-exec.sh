#!/system/bin/sh
# Benchmark: Local (bionic) versus Local Debian (proot) on the phone.
#
# WHAT THIS MEASURES
# The cost of the proot layer itself, not of the guest userspace: the same
# workload, run once through the app's own shell and once through
# `proot -r <rootfs> -0 ...`. Two workloads, because proot pays per syscall and
# the ratio differs:
#   loop  - 2000 iterations of a shell loop (interpreter-bound, few syscalls)
#   fork  - 50 subprocess spawns (proot translates every syscall of every child)
#
# It prints every run and the median, and nothing else. No number is claimed
# here: run it on the device and read the output.
#
# HOW TO RUN (on the phone, in the app's own shell - the bash tool, or Termux):
#   sh /data/data/<pkg>/files/bench-exec.sh --files-dir /data/data/<pkg>/files
#
# WHAT IT NEEDS
#   <files>/debian-rootfs                      the extracted rootfs (boot path)
#   <files>/../lib/libproot.so, libprootloader.so   staged by scripts/stage-proot.sh
# The proot argv is the same shape proot.rs builds. If that changes, this must
# change with it or the number stops describing the app.
set -u

FILES=""
NATIVE=""
RUNS=10

while [ $# -gt 0 ]; do
    case "$1" in
        --files-dir) FILES="$2"; shift 2 ;;
        --native-dir) NATIVE="$2"; shift 2 ;;
        --runs) RUNS="$2"; shift 2 ;;
        -h|--help) sed -n '2,26p' "$0"; exit 0 ;;
        *) echo "bench: unknown argument $1" >&2; exit 2 ;;
    esac
done

[ -n "$FILES" ] || { echo "bench: --files-dir is required" >&2; exit 2; }
[ -d "$FILES/debian-rootfs" ] || {
    echo "bench: no extracted rootfs at $FILES/debian-rootfs - open the app once, or switch to Local Debian and wait for the boot line" >&2
    exit 1
}
[ -n "$NATIVE" ] || NATIVE="$(dirname "$FILES")/lib"
[ -f "$NATIVE/libproot.so" ] || { echo "bench: no libproot.so in $NATIVE" >&2; exit 1; }
[ -f "$NATIVE/libprootloader.so" ] || { echo "bench: no libprootloader.so in $NATIVE" >&2; exit 1; }

ROOTFS="$FILES/debian-rootfs"
PROOT_TMP_DIR="$FILES/proot-tmp"
PROOT_L2S_DIR="$ROOTFS/.l2s"
export PROOT_TMP_DIR PROOT_L2S_DIR
export PROOT_LOADER="$NATIVE/libprootloader.so"
mkdir -p "$PROOT_TMP_DIR" "$PROOT_L2S_DIR" 2>/dev/null

# DNS: Android's resolver file is not readable by a normal app on newer
# releases, so the app writes its own copy. Same bind proot.rs uses.
RESOLV="$FILES/reev-resolv.conf"

# Run one workload on one side. $1 = local|debian, $2 = workload text.
exec_side() {
    if [ "$1" = "debian" ]; then
        set -- "$NATIVE/libproot.so" \
            -r "$ROOTFS" -0 \
            -b /dev -b /proc -b /sys \
            -b "$FILES" \
            -b /sdcard:/storage/emulated/0 \
            -b "$RESOLV:/run/systemd/resolve/stub-resolv.conf" \
            --link2symlink \
            -w /root \
            /bin/sh -c "$2"
        "$@" >/dev/null 2>&1
    else
        "$LOCAL_SH" -c "$2" >/dev/null 2>&1
    fi
}

LOOP='i=0; while [ $i -lt 2000 ]; do i=$((i+1)); done'
FORK='i=0; while [ $i -lt 50 ]; do /bin/sh -c : ; i=$((i+1)); done'

# Nanoseconds where the shell's date has %N (toybox and coreutils both do);
# otherwise seconds. time_one reports milliseconds either way.
clock_ns() { date +%s%N 2>/dev/null; }
SCALE=1000000
# The phone's shell. Overridable so the harness itself can be exercised off-device
# (a stub proot plus a desktop shell), where its numbers mean nothing but its
# logic can still be checked.
LOCAL_SH="${REEV_BENCH_LOCAL_SH:-/system/bin/sh}"

time_one() { # $1 = side, $2 = workload -> milliseconds
    a=$(clock_ns)
    case "$a" in
        ""|*N*) a=$(date +%s); exec_side "$1" "$2"; b=$(date +%s); echo "$(( (b - a) * 1000 ))" ;;
        *) exec_side "$1" "$2"; b=$(clock_ns); echo "$(( (b - a) / SCALE ))" ;;
    esac
}

median() { sort -n | awk '{ a[NR] = $1 } END { if (NR == 0) { print "n/a"; exit } print (NR % 2) ? a[(NR+1)/2] : int((a[NR/2] + a[NR/2+1]) / 2) }'; }

echo "bench: rootfs=$ROOTFS"
echo "bench: proot=$NATIVE/libproot.so runs=$RUNS arch=$(uname -m)"
echo "bench: android=$(getprop ro.build.version.release 2>/dev/null) model=$(getprop ro.product.model 2>/dev/null)"

for wl in loop fork; do
    case "$wl" in
        loop) body="$LOOP" ;;
        fork) body="$FORK" ;;
    esac
    echo "--- workload: $wl"
    for side in local debian; do
        # One untimed warm-up: the first proot call pays for the loader and the
        # guest's page cache. Timing it would punish whichever side ran second.
        exec_side "$side" "$body"
        times=""
        i=0
        while [ $i -lt "$RUNS" ]; do
            times="$times$(time_one "$side" "$body")
"
            i=$((i + 1))
        done
        printf '%s: runs=%s ' "$side" "$(echo "$times" | tr '\n' ' ')"
        printf 'median_ms=%s\n' "$(echo "$times" | median)"
    done
done

echo "bench: done. Report these with the device model and Android version above;"
echo "bench: a figure without them is not comparable to anything."
