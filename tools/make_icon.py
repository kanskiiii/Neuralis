"""The app icon, composed from a screenshot of the real brain (black theme, no spine or names).
Usage: python tools/make_icon.py shot.png left top size"""
import sys, numpy as np
from PIL import Image, ImageDraw, ImageFilter
x, y, s = map(int, sys.argv[2:5]); S = 1024
art = Image.open(sys.argv[1]).convert('RGB').crop((x, y, x + s, y + s)).resize((S, S), Image.LANCZOS)
yy, xx = np.mgrid[0:S, 0:S] / S
bg = np.stack([16 + 26 * (1 - yy), 20 + 24 * (1 - yy) + 12 * xx, 52 + 66 * (1 - yy) + 22 * xx], -1)
m = Image.new('L', (S * 2, S * 2), 0); ImageDraw.Draw(m).rounded_rectangle((72, 72, S * 2 - 72, S * 2 - 72), 450, fill=255); m = m.resize((S, S), Image.LANCZOS)
for name, px in (('32x32', 32), ('128x128', 128), ('icon', 512), ('ico', 256)):
    soft = 6 if px < 64 else 1  # small sizes need broad strokes, not points
    a = np.clip(np.asarray(art.filter(ImageFilter.GaussianBlur(soft)), float) - 8, 0, 255) * (1.15 if px < 64 else .95)
    g = np.asarray(art.filter(ImageFilter.GaussianBlur(34)), float) * .12
    im = Image.fromarray((255 - (255 - np.clip(bg, 0, 255)) * (1 - np.clip(a + g, 0, 255) / 255)).astype('u1')).convert('RGBA'); im.putalpha(m)
    if name == 'ico': im.save('src-tauri/icons/icon.ico', sizes=[(k, k) for k in (16, 24, 32, 48, 64, 128, 256)])
    else: im.resize((px, px), Image.LANCZOS).save(f'src-tauri/icons/{name}.png')
