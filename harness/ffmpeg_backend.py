#!/usr/bin/env python3
"""FFmpeg substitute backend for Wine app flow testing.

Replaces the incomplete Media Foundation parts in Wine: record the virtual
screen, preview, trim, export video, edit photos, and open or edit video
files sent by the user. Results prove the flow with a substitute backend,
never the app's own Windows encoder.
"""
import json, math, os, subprocess


def run(cmd, timeout=120):
    return subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)


def _ok(path, min_size=1000):
    return os.path.exists(path) and os.path.getsize(path) > min_size


def _num(value, low, high):
    return (isinstance(value, (int, float)) and not isinstance(value, bool)
            and math.isfinite(value) and low <= value <= high)


def _fresh(out, *inputs):
    """Remove a stale output so an old file cannot pass as a new result.

    Refuses to delete an input file when out points at the same path.
    Returns False when the output cannot be made fresh safely.
    """
    out_real = os.path.realpath(out)
    for src in inputs:
        if src and os.path.realpath(src) == out_real:
            return False
    try:
        if os.path.lexists(out):
            os.unlink(out)
    except OSError:
        return False
    return True


def probe(path):
    r = run(['ffprobe', '-v', 'error', '-show_entries',
             'format=duration,size:stream=codec_type,codec_name,width,'
             'height,r_frame_rate', '-of', 'json', path], timeout=30)
    if r.returncode != 0:
        return None
    try:
        return json.loads(r.stdout)
    except ValueError:
        return None


def record_screen(display, out, seconds=3, area=None, fps=15,
                  resolution=(1366, 768)):
    """Record the virtual screen. area=(x, y, w, h) for an area recording."""
    if not _num(seconds, 0.1, 3600) or not _num(fps, 1, 60):
        return False
    w, h = resolution
    if not (_num(w, 2, 7680) and _num(h, 2, 4320)):
        return False
    vf = []
    if area:
        x, y, aw, ah = area
        # yuv420p needs even crop size; the crop must stay on screen.
        if not all(_num(v, 0, 7680) for v in area):
            return False
        if aw < 2 or ah < 2 or aw % 2 or ah % 2 or x + aw > w or y + ah > h:
            return False
        vf = ['-vf', f'crop={aw}:{ah}:{x}:{y}']
    if not _fresh(out):
        return False
    cmd = ['ffmpeg', '-y', '-loglevel', 'error', '-f', 'x11grab',
           '-framerate', str(fps), '-video_size', f'{w}x{h}', '-i', display,
           '-t', str(seconds)] + vf + \
          ['-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-preset', 'ultrafast',
           '-threads', '1', out]
    r = run(cmd, timeout=seconds + 60)
    return r.returncode == 0 and _ok(out)


def preview_frame(video, at, out):
    if not _num(at, 0, 86400) or not _fresh(out, video):
        return False
    r = run(['ffmpeg', '-y', '-loglevel', 'error', '-ss', str(at), '-i', video,
             '-frames:v', '1', out], timeout=30)
    return r.returncode == 0 and _ok(out)


def trim(video, start, seconds, out):
    if not _num(start, 0, 86400) or not _num(seconds, 0.1, 3600):
        return False
    if not _fresh(out, video):
        return False
    r = run(['ffmpeg', '-y', '-loglevel', 'error', '-ss', str(start),
             '-i', video, '-t', str(seconds), '-c:v', 'libx264',
             '-pix_fmt', 'yuv420p', '-preset', 'ultrafast', '-threads', '1',
             '-an', out],
            timeout=90)
    return r.returncode == 0 and _ok(out)


def export_resize(video, width, height, out):
    # yuv420p needs even dimensions.
    if not (_num(width, 2, 7680) and _num(height, 2, 4320)):
        return False
    if int(width) % 2 or int(height) % 2 or not _fresh(out, video):
        return False
    r = run(['ffmpeg', '-y', '-loglevel', 'error', '-i', video,
             '-vf', f'scale={int(width)}:{int(height)}', '-c:v', 'libx264',
             '-pix_fmt', 'yuv420p', '-preset', 'ultrafast', '-threads', '1',
             '-an', out],
            timeout=90)
    return r.returncode == 0 and _ok(out)


def export_webm(video, out):
    if not _fresh(out, video):
        return False
    r = run(['ffmpeg', '-y', '-loglevel', 'error', '-i', video,
             '-c:v', 'libvpx-vp9', '-b:v', '400k', '-threads', '1', '-an', out],
            timeout=120)
    return r.returncode == 0 and _ok(out)


def export_gif(video, out):
    if not _fresh(out, video):
        return False
    r = run(['ffmpeg', '-y', '-loglevel', 'error', '-i', video,
             '-vf', 'fps=8,scale=480:-1', out], timeout=90)
    return r.returncode == 0 and _ok(out)


def photo_edit(src, out, vf):
    """vf examples: crop, scale, transpose, hue=s=0, eq=brightness=0.1."""
    if not isinstance(vf, str) or not vf or len(vf) > 512:
        return False
    if not _fresh(out, src):
        return False
    r = run(['ffmpeg', '-y', '-loglevel', 'error', '-i', src, '-vf', vf, out],
            timeout=60)
    return r.returncode == 0 and _ok(out, 500)
