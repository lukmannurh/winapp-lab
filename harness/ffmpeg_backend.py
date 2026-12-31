#!/usr/bin/env python3
"""FFmpeg substitute backend for Wine app flow testing.

Replaces the incomplete Media Foundation parts in Wine: record the virtual
screen, preview, trim, export video, edit photos, and open or edit video
files sent by the user. Results prove the flow with a substitute backend,
never the app's own Windows encoder.
"""
import json, os, subprocess


def run(cmd, timeout=120):
    return subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)


def _ok(path, min_size=1000):
    return os.path.exists(path) and os.path.getsize(path) > min_size


def probe(path):
    r = run(['ffprobe', '-v', 'error', '-show_entries',
             'format=duration,size:stream=codec_type,codec_name,width,'
             'height,r_frame_rate', '-of', 'json', path], timeout=30)
    return json.loads(r.stdout) if r.returncode == 0 else None


def record_screen(display, out, seconds=3, area=None, fps=15,
                  resolution=(1366, 768)):
    """Record the virtual screen. area=(x, y, w, h) for an area recording."""
    vf = []
    if area:
        x, y, w, h = area
        vf = ['-vf', f'crop={w}:{h}:{x}:{y}']
    w, h = resolution
    cmd = ['ffmpeg', '-y', '-loglevel', 'error', '-f', 'x11grab',
           '-framerate', str(fps), '-video_size', f'{w}x{h}', '-i', display,
           '-t', str(seconds)] + vf + \
          ['-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-preset', 'ultrafast',
           out]
    r = run(cmd, timeout=seconds + 60)
    return r.returncode == 0 and _ok(out)


def preview_frame(video, at, out):
    r = run(['ffmpeg', '-y', '-loglevel', 'error', '-ss', str(at), '-i', video,
             '-frames:v', '1', out], timeout=30)
    return r.returncode == 0 and _ok(out)


def trim(video, start, seconds, out):
    r = run(['ffmpeg', '-y', '-loglevel', 'error', '-ss', str(start),
             '-i', video, '-t', str(seconds), '-c:v', 'libx264',
             '-pix_fmt', 'yuv420p', '-preset', 'ultrafast', '-an', out],
            timeout=90)
    return r.returncode == 0 and _ok(out)


def export_resize(video, width, height, out):
    r = run(['ffmpeg', '-y', '-loglevel', 'error', '-i', video,
             '-vf', f'scale={width}:{height}', '-c:v', 'libx264',
             '-pix_fmt', 'yuv420p', '-preset', 'ultrafast', '-an', out],
            timeout=90)
    return r.returncode == 0 and _ok(out)


def export_webm(video, out):
    r = run(['ffmpeg', '-y', '-loglevel', 'error', '-i', video,
             '-c:v', 'libvpx-vp9', '-b:v', '400k', '-an', out], timeout=120)
    return r.returncode == 0 and _ok(out)


def export_gif(video, out):
    r = run(['ffmpeg', '-y', '-loglevel', 'error', '-i', video,
             '-vf', 'fps=8,scale=480:-1', out], timeout=90)
    return r.returncode == 0 and _ok(out)


def photo_edit(src, out, vf):
    """vf examples: crop, scale, transpose, hue=s=0, eq=brightness=0.1."""
    r = run(['ffmpeg', '-y', '-loglevel', 'error', '-i', src, '-vf', vf, out],
            timeout=60)
    return r.returncode == 0 and _ok(out, 500)
