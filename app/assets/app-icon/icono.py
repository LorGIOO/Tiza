# Dibuja el icono de Tiza: una barra de tiza que acaba de dejar un trazo.
# Uso: python icono.py (desde esta carpeta; necesita Pillow)
from math import cos, sin, radians
from PIL import Image, ImageDraw

FONDO, BORDE = (38, 38, 37, 255), (74, 74, 71, 255)
TIZA, SOMBRA, CARA = (241, 239, 232, 255), (198, 194, 181, 255), (255, 254, 250, 255)

def icono(px):
    k = 8 if px <= 64 else 4
    n = px * k; e = n / 512; chico = px <= 24
    im = Image.new('RGBA', (n, n)); d = ImageDraw.Draw(im)
    caja = [0, 0, n - 1, n - 1]
    d.rounded_rectangle(caja, 112 * e, fill=FONDO)
    if px > 40:
        d.rounded_rectangle(caja, 112 * e, outline=BORDE, width=round(8 * e))
    def bola(x, y, r):
        d.ellipse([(x - r) * e, (y - r) * e, (x + r) * e, (y + r) * e], fill=TIZA)
    # El trazo y, en grande, el polvo del principio.
    a, b, g = (96, 416, 54) if chico else (196, 330, 40)
    d.line([a * e, 398 * e, b * e, 398 * e], fill=TIZA, width=round(g * e)); bola(a, 398, g / 2); bola(b, 398, g / 2)
    if px > 32:
        for x, y, r in ((172, 386, 13), (168, 408, 11), (148, 396, 10), (130, 407, 7), (127, 386, 6), (108, 398, 5)):
            bola(x, y, r)
    # La barra, girada 36° sobre su punta.
    z = 1.16 if chico else 1.0; c, s = cos(radians(36)) * z, sin(radians(36)) * z
    en = lambda v: [((228 + x * c - y * s) * e, (382 + x * s + y * c) * e) for x, y in v]
    arco = lambda x, y, r, i, j: [(x + r * cos(radians(t)), y + r * sin(radians(t))) for t in range(i, j + 1, 5)]
    d.polygon(en([(-48, -262)] + arco(-14, -30, 34, 180, 180) + arco(-14, -30, 34, 90, 180)[::-1] + arco(14, -30, 34, 0, 90)[::-1] + [(48, -262)]), fill=TIZA)
    d.polygon(en([(16, -262), (16, 4)] + arco(14, -30, 34, 0, 85)[::-1] + [(48, -262)]), fill=SOMBRA)
    d.polygon(en([(48 * cos(radians(t)), -262 + 19 * sin(radians(t))) for t in range(0, 360, 4)]), fill=CARA)
    return im.resize((px, px), Image.LANCZOS)

T = [16, 20, 24, 32, 40, 48, 64, 128, 256]
ic = {p: icono(p) for p in T}
ic[256].save('icono.ico', sizes=[(p, p) for p in T], append_images=[ic[p] for p in T if p != 256])
for p in (128, 256, 512):
    (ic.get(p) or icono(p)).save(f'icono-{p}.png')
