#!/bin/sh
# Build patched mfreadwrite.dll (Wine 12.0-rc2 writer.c + reader.c) with mingw.
set -e
cd "$(dirname "$0")"
GCC=x86_64-w64-mingw32-gcc
for f in writer guids aac_mft; do
  nice -n 19 $GCC -c -O1 -I. -D_WIN32_WINNT=0x0A00 $f.c -o $f.o
done
nice -n 19 $GCC -shared -O1 -o mfreadwrite.dll writer.o guids.o aac_mft.o mfreadwrite.def \
  -lmfplat -lmf -lmfuuid -lole32 -luuid -lpathcch
echo "built mfreadwrite.dll"
