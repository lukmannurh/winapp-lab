#!/bin/sh
# Check that services/wlab-capture matches the ffmpeg capture path.
#
# Run from the repository root after setup built the helper:
#     sh services/capture-rs/verify.sh
#
# The script starts its own Xvfb on :78, so it does not touch :99.
# It needs ffmpeg, python3, and the built helper. Exit code 0 means the
# bytes and the JSON shape match.
set -u

ROOT=$(cd "$(dirname "$0")/../.." && pwd)
BIN="$ROOT/services/wlab-capture"
DISP=":78"
W=800
H=600
TMP=$(mktemp -d)
FAIL=0

cleanup() {
    [ -n "${XPID:-}" ] && kill "$XPID" 2>/dev/null
    rm -rf "$TMP"
}
trap cleanup EXIT INT TERM

if [ ! -x "$BIN" ]; then
    echo "FAIL: $BIN belum dibangun (jalankan python3 setup.py)" >&2
    exit 1
fi

Xvfb "$DISP" -screen 0 "${W}x${H}x24" -nolisten tcp >/dev/null 2>&1 &
XPID=$!
sleep 2
export DISPLAY="$DISP"
xsetroot -solid '#204060' 2>/dev/null || true
sleep 1

# 1. Byte equality against ffmpeg for one frame, alpha filled.
ffmpeg -hide_banner -loglevel error -f x11grab -draw_mouse 0 \
    -video_size "${W}x${H}" -i "$DISP" -frames:v 1 -pix_fmt bgra \
    -f rawvideo -y "$TMP/ff.raw" || exit 1
"$BIN" --display "$DISP" --size "${W}x${H}" --frames 1 --fps 10 \
    --raw-frame "$TMP/rs.raw" --out "$TMP/rs.jsonl" 2>/dev/null || exit 1
if cmp -s "$TMP/ff.raw" "$TMP/rs.raw"; then
    echo "PASS: piksel identik dengan ffmpeg (BGRA, alfa 255)"
else
    echo "FAIL: piksel beda dari ffmpeg"
    FAIL=1
fi

# 2. Same JSON keys and same dirty-rect count as services/vcapture.py.
python3 "$ROOT/services/vcapture.py" --display "$DISP" --size "${W}x${H}" \
    --frames 5 --fps 10 --out "$TMP/py.jsonl" 2>/dev/null || exit 1
"$BIN" --display "$DISP" --size "${W}x${H}" --frames 5 --fps 10 \
    --out "$TMP/rs5.jsonl" 2>/dev/null || exit 1
python3 - "$TMP/py.jsonl" "$TMP/rs5.jsonl" <<'PY' || FAIL=1
import json, sys
py = [json.loads(x) for x in open(sys.argv[1])]
rs = [json.loads(x) for x in open(sys.argv[2])]
if len(py) != len(rs):
    print(f"FAIL: jumlah bingkai {len(rs)} != {len(py)}"); sys.exit(1)
if list(py[0]) != list(rs[0]):
    print(f"FAIL: kunci beda {list(rs[0])} != {list(py[0])}"); sys.exit(1)
full = [0, 0, rs[0]["item"]["width"], rs[0]["item"]["height"]]
if rs[0]["dirty_rects"] != [full] or py[0]["dirty_rects"] != [full]:
    print("FAIL: bingkai 0 tidak penuh"); sys.exit(1)
# Screen is static here, so both paths must report the same rects.
for a, b in zip(py, rs):
    if a["dirty_rects"] != b["dirty_rects"]:
        print(f"FAIL: bingkai {b['frame']} beda {b['dirty_rects']} != {a['dirty_rects']}")
        sys.exit(1)
print(f"PASS: {len(rs)} bingkai, kunci sama, bingkai 0 penuh, rect sama di kedua jalur")
PY

# 3. Usage guards.
"$BIN" --size 5000x5000 >/dev/null 2>&1
[ $? -eq 2 ] && echo "PASS: ukuran di atas 3840x2160 ditolak" || { echo "FAIL: ukuran besar diterima"; FAIL=1; }
"$BIN" --fps 60 >/dev/null 2>&1
[ $? -eq 2 ] && echo "PASS: fps di atas 30 ditolak" || { echo "FAIL: fps besar diterima"; FAIL=1; }

# 4. Damage mode with no app window exits 5, fixed rate unaffected.
"$BIN" --display "$DISP" --size "${W}x${H}" --frames 2 --damage >/dev/null 2>&1
[ $? -eq 5 ] && echo "PASS: damage tanpa jendela aplikasi keluar 5" || { echo "FAIL: damage tanpa jendela tidak keluar 5"; FAIL=1; }

[ "$FAIL" -eq 0 ] && echo "SEMUA CEK LULUS" || echo "ADA CEK GAGAL"
exit "$FAIL"
