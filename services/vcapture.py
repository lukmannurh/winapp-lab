#!/usr/bin/env python3
"""Virtual Desktop Duplication and Graphics Capture alternative.

Wine has no DXGI DuplicateOutput and no Windows Graphics Capture.
This service gives agents the same test data from the Linux side:
frames from the virtual display, a present timestamp per frame, and
dirty rectangles between frames, in the shape of DXGI_OUTDUPL_FRAME_INFO
and a GraphicsCaptureItem size. It is virtual capture of the Xvfb
framebuffer. It is not DXGI, not WGC, and not GPU proof.

Usage: vcapture.py [--display :99] [--size 1024x600] [--frames 30]
                   [--fps 10] [--out frames.jsonl]
Stdlib only. One ffmpeg process, one thread, frames held one at a time.
"""
import argparse, json, re, subprocess, sys, time


def dirty_rect(prev, cur, w, h):
    """Bounding box of changed pixels between two BGRA frames, or None."""
    if len(cur) != w * h * 4 or (prev is not None and len(prev) != len(cur)):
        raise ValueError('ukuran frame tidak cocok')
    if prev is None:
        return [0, 0, w, h]
    if prev == cur:
        return None
    stride = w * 4
    top = bottom = None
    left, right = w, 0
    for y in range(h):
        a = prev[y * stride:(y + 1) * stride]
        b = cur[y * stride:(y + 1) * stride]
        if a == b:
            continue
        if top is None:
            top = y
        bottom = y
        # Row XOR as one big int: first and last changed pixel at C
        # speed. A per-byte Python scan took 51 ms for a 300x200
        # window change at 1024x600; this takes about 4 ms.
        x = int.from_bytes(a, 'little') ^ int.from_bytes(b, 'little')
        left = min(left, ((x & -x).bit_length() - 1) // 32)
        right = max(right, (x.bit_length() - 1) // 32 + 1)
    if top is None:
        return None
    return [left, top, right - left, bottom - top + 1]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--display', default=':99')
    ap.add_argument('--size', default='1024x600')
    ap.add_argument('--frames', type=int, default=30)
    ap.add_argument('--fps', type=int, default=10)
    ap.add_argument('--out', default='-')
    a = ap.parse_args()
    m = re.fullmatch(r'(\d+)x(\d+)', a.size)
    if not m or not re.fullmatch(r':\d+(\.\d+)?', a.display):
        print('size harus WxH, display harus :99', file=sys.stderr)
        return 2
    w, h = int(m.group(1)), int(m.group(2))
    # Cap frame memory: two BGRA frames at 3840x2160 are about 66 MB.
    if not (1 <= w <= 3840 and 1 <= h <= 2160):
        print('size maksimum 3840x2160', file=sys.stderr)
        return 2
    if not 1 <= a.frames <= 600 or not 1 <= a.fps <= 30:
        print('frames 1..600, fps 1..30', file=sys.stderr)
        return 2
    cmd = ['nice', '-n', '19', 'ffmpeg', '-hide_banner', '-loglevel', 'error',
           '-f', 'x11grab', '-framerate', str(a.fps), '-video_size', a.size,
           '-i', a.display, '-frames:v', str(a.frames),
           '-pix_fmt', 'bgra', '-f', 'rawvideo', '-']
    out = sys.stdout if a.out == '-' else open(a.out, 'w')
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE)
    frame_bytes = w * h * 4
    prev = None
    changed = 0
    start = time.monotonic()
    try:
        for i in range(a.frames):
            cur = proc.stdout.read(frame_bytes)
            if len(cur) < frame_bytes:
                print(f'vcapture: short frame {i}', file=sys.stderr)
                return 1
            rect = dirty_rect(prev, cur, w, h)
            if rect:
                changed += 1
            rec = {
                'frame': i,
                'present_time_ms': round((time.monotonic() - start) * 1000),
                'item': {'width': w, 'height': h},
                'dirty_rects': [rect] if rect else [],
                'accumulated_frames': 1 if rect else 0,
                'source': 'virtual-xvfb',
            }
            out.write(json.dumps(rec) + '\n')
            out.flush()
            prev = cur
    finally:
        proc.stdout.close()
        try:
            proc.wait(timeout=10)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait(timeout=10)
        if out is not sys.stdout:
            out.close()
    print(f'vcapture {a.frames} frames, {changed} changed, '
          f'{w}x{h} virtual, not DXGI or WGC', file=sys.stderr)
    return 0


if __name__ == '__main__':
    sys.exit(main())
