#!/bin/sh
# Build explorer.exe patch lokal dari sumber Wine 12.0-rc2 resmi
# (programs/explorer, unduh gitlab.winehq.org wine/wine tag wine-12.0-rc2)
# + balloon.patch pada systray.c. Mingw x86_64, import lib dari Wine portabel.
set -e
cd "$(dirname "$0")"
ROOT="${WINE_SRC_ROOT:-$HOME/wine-test}"
GCC=x86_64-w64-mingw32-gcc
WINDRES=x86_64-w64-mingw32-windres
INC="-I. -I$ROOT/balloon-src/include -D_WIN32_WINNT=0x0A00 -D__WINESRC__ -D__USE_MINGW_ANSI_STDIO=0 -include wine_compat.h"
for f in appbar desktop explorer startmenu systray; do
  nice -n 19 $GCC -c -O1 $INC $f.c -o $f.o
done
nice -n 19 $WINDRES -I. explorer.rc -o explorer_res.o
nice -n 19 $GCC -O1 -mwindows -municode -o explorer.exe \
  appbar.o desktop.o explorer.o startmenu.o systray.o explorer_res.o \
  "$ROOT/wine-12.0-rc2-amd64-wow64/lib/wine/x86_64-windows/libwin32u.a" \
  "$ROOT/wine-12.0-rc2-amd64-wow64/lib/wine/x86_64-windows/libntdll.a" \
  -lrpcrt4 -luser32 -lgdi32 -ladvapi32 \
  -lcomctl32 -lshell32 -loleaut32 -lole32 -lshlwapi -luuid
echo "built explorer.exe"
# Tandai sebagai Wine builtin (tanda di DOS stub offset 0x40, sama seperti
# explorer.exe bawaan) agar loader Wine memuat driver grafis winex11.drv.
python3 - <<'PYEOF'
d = bytearray(open('explorer.exe','rb').read())
sig = b'Wine builtin DLL\x00'
d[0x40:0x40+len(sig)] = sig
open('explorer.exe','wb').write(d)
PYEOF
