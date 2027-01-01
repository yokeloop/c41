# The bot's pictures: avatar.mp4 (the cassette winds the film in and lets it out), avatar.jpg, intro.png.
#   uv run --with pycairo --with pillow python brand/make.py <folder with four photos, 4:5>     needs ffmpeg
import cairo, math, subprocess, sys, pathlib
from PIL import Image, ImageOps, ImageChops
HERE = pathlib.Path(__file__).parent
INK, AMBER = (.925, .925, .925), (.910, .690, .294)
def ease(t): t = min(1, max(0, t)); return t * t * (3 - 2 * t)
def span(t, a, b): return ease((t - a) / (b - a))
def mark(c, out=36, turn=None, holes=0, run=0, teeth=1):
    """`out` how far the film stands out, `turn` of the spool, `holes` how visible the perforation is, `run` how far it has moved"""
    c.set_source_rgb(*INK); c.set_line_width(13); c.arc(44, 50, 27.5, math.radians(47.2), math.radians(312.8)); c.stroke()
    c.arc(44, 50, 7, 0, 7); c.fill()
    if turn is not None:
        c.save(); c.translate(44, 50); c.rotate(turn)
        for i in range(3): c.rotate(math.tau / 3); c.rectangle(-1.4, -6 - 4.2 * teeth, 2.8, 5); c.fill()
        c.restore()
    if out > .2:
        c.save(); c.rectangle(59, 44, out, 12); c.clip(); c.set_source_rgb(*AMBER); c.paint()
        if holes:
            c.set_source_rgba(0, 0, 0, holes)
            x = 59 + run % 7 - 7
            while x < 59 + out:
                c.rectangle(x + 2, 48.3, 3.4, 3.4); c.fill(); x += 7
        c.restore()
def frame(t, size):
    s = cairo.ImageSurface(cairo.FORMAT_RGB24, size, size); c = cairo.Context(s); c.set_source_rgb(0, 0, 0); c.paint()
    k = size / 136; c.translate(size / 2 - 52.5 * k, size / 2 - 50 * k); c.scale(k, k)
    wound, pulled, home = span(t, .7, 1.7), span(t, 1.9, 3.3), span(t, 3.5, 4.5)
    out = 36 * (1 - wound) + 70 * pulled - 34 * home
    way = -36 * wound + 70 * pulled - 34 * home          # the film and the spool move together
    mark(c, out, way / 7.5, min(span(t, 1.9, 2.3), 1 - span(t, 4.0, 4.5)), way, min(span(t, .3, .7), 1 - span(t, 4.4, 4.8)))
    return s
def save(s, p): Image.frombuffer('RGBA', (s.get_width(), s.get_height()), bytes(s.get_data()), 'raw', 'BGRA', s.get_stride(), 1).convert('RGB').save(p, quality=95)
N, FPS, SIZE = 150, 30, 800
ff = subprocess.Popen(['ffmpeg', '-y', '-v', 'error', '-f', 'rawvideo', '-pix_fmt', 'bgra', '-s', f'{SIZE}x{SIZE}', '-r', str(FPS), '-i', '-', '-an', '-c:v', 'libx264', '-crf', '16', '-preset', 'slow', '-pix_fmt', 'yuv420p', '-movflags', '+faststart', str(HERE / 'avatar.mp4')], stdin=subprocess.PIPE)
for i in range(N): ff.stdin.write(bytes(frame(i / FPS, SIZE).get_data()))
ff.stdin.close(); assert ff.wait() == 0
save(frame(0, SIZE), HERE / 'avatar.jpg')
if len(sys.argv) > 1:
    W, H = 1280, 720; im = Image.new('RGB', (W, H))
    s = cairo.ImageSurface(cairo.FORMAT_RGB24, 420, 300); c = cairo.Context(s); c.scale(3, 3); c.translate(-10, 0); mark(c, turn=None)
    im.paste(Image.frombuffer('RGBA', (420, 300), bytes(s.get_data()), 'raw', 'BGRA', s.get_stride(), 1).convert('RGB'), ((W - 260) // 2, 40))
    w, h = 300, 340
    for i, p in enumerate(sorted(pathlib.Path(sys.argv[1]).glob('*.jpg'))[:4]):
        a = ImageOps.fit(Image.open(p).convert('RGB'), (w, h)); n = ImageChops.multiply(ImageOps.invert(a).point(lambda v: int(v * .8 + 32)), Image.new('RGB', (w, h), (217, 121, 47)))
        cut = [0, 0, w // 2, w][i]                      # negative, negative, half developed, developed
        n.paste(a.crop((0, 0, cut, h)), (0, 0)) if cut else None
        if i == 2: n.paste(Image.new('RGB', (4, h), (232, 176, 75)), (cut - 2, 0))
        im.paste(n, (22 + i * 312, 350))
    im.resize((640, 360), Image.LANCZOS).save('intro.png')
