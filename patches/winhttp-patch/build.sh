#!/bin/sh
# Build winhttp.dll patch dari sumber Wine 12.0-rc2 dlls/winhttp.
# Patch: WinHttpOpen menerima AUTOMATIC_PROXY seperti DEFAULT_PROXY
# (upstream mengabaikannya, proxy tidak pernah dipakai).
set -e
cd "$(dirname "$0")"
GCC=x86_64-w64-mingw32-gcc
for f in cookie handle main net request session socket url; do
  nice -n 19 $GCC -c -O1 -Iwineinc -I. -Izlib-1.3.1 -D_WIN32_WINNT=0x0A00 \
    -DSECURITY_WIN32 -D_WINHTTP_INTERNAL_ -DCOBJMACROS \
    -Wno-unused-function $f.c -o $f.o
done
$GCC -c -O1 stubs.c -o stubs.o
for f in adler32 crc32 inflate inffast inftrees zutil; do
  nice -n 19 $GCC -c -O1 -Izlib-1.3.1 zlib-1.3.1/$f.c -o z_$f.o
done
nice -n 19 $GCC -shared -O1 -o winhttp.dll cookie.o handle.o main.o net.o \
  request.o session.o socket.o url.o stubs.o z_*.o winhttp.def \
  -lws2_32 -lsecur32 -lcrypt32 -lole32 -loleaut32 -luuid -liphlpapi \
  -lshlwapi -ladvapi32 -ldhcpcsvc -lwininet
echo "built winhttp.dll"
