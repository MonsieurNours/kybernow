# Une illustration au trait et en aplats (lac de montagne), ouverte dans Paint
# pour la capture « Apple Pencil ». Dessinée ici, sans image d'autrui.
#   python3 make-drawing.py sortie.png
import math, random, sys
from PIL import Image, ImageDraw, ImageFilter

W, H = 1800, 1200
S = 2  # suréchantillonnage, pour des traits lisses
random.seed(7)
img = Image.new("RGB", (W * S, H * S), "#f6efe4")
d = ImageDraw.Draw(img)

def lerp(a, b, t): return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))
def hexc(h): h = h.lstrip("#"); return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))

# Ciel en dégradé, soleil.
top, bottom = hexc("#f7c59f"), hexc("#fbe9d0")
for y in range(int(H * 0.62 * S)):
    d.line([(0, y), (W * S, y)], fill=lerp(top, bottom, y / (H * 0.62 * S)))
d.ellipse([1240 * S, 170 * S, 1460 * S, 390 * S], fill="#ff9f68")

def ridge(base, amp, seed, color, jag=0.0):
    rnd = random.Random(seed)
    pts = [(0, H * S)]
    phase = [rnd.uniform(0, 6) for _ in range(3)]
    for x in range(0, W + 10, 10):
        y = base - amp * (0.55 * math.sin(x / 260 + phase[0]) + 0.3 * math.sin(x / 120 + phase[1]) + 0.15 * math.sin(x / 47 + phase[2]))
        y += rnd.uniform(-jag, jag)
        pts.append((x * S, y * S))
    pts.append((W * S, H * S))
    d.polygon(pts, fill=color)
    return pts

ridge(520, 170, 1, "#c98f8a")
ridge(600, 140, 2, "#8f6f8f", 4)
ridge(690, 90, 3, "#4f5d7a", 3)

# Lac et reflets.
lake_top = int(H * 0.66)
d.rectangle([0, lake_top * S, W * S, H * S], fill="#5e7f9c")
for i in range(26):
    y = random.randint(lake_top + 10, H - 30)
    x = random.randint(0, W - 300)
    d.line([(x * S, y * S), ((x + random.randint(80, 320)) * S, y * S)], fill="#9bb7cf", width=random.randint(3, 6) * S)
d.line([(1260 * S, (lake_top + 40) * S), (1440 * S, (lake_top + 40) * S)], fill="#ffb98f", width=8 * S)
d.line([(1290 * S, (lake_top + 70) * S), (1410 * S, (lake_top + 70) * S)], fill="#ffb98f", width=6 * S)

# Rive et sapins.
d.polygon([(0, (lake_top - 10) * S), (700 * S, (lake_top + 5) * S), (760 * S, (lake_top + 40) * S), (0, (lake_top + 60) * S)], fill="#2f4a3f")
def pine(x, base, h):
    w = h * 0.42
    for k in range(4):
        t = k / 4
        y0 = base - h * (0.25 + t * 0.7)
        d.polygon([(x * S, (y0 - h * 0.28) * S), ((x - w * (1 - t * 0.7) / 2) * S, (y0 + h * 0.12) * S),
                   ((x + w * (1 - t * 0.7) / 2) * S, (y0 + h * 0.12) * S)], fill="#203a31")
    d.line([(x * S, base * S), (x * S, (base - h * 0.2) * S)], fill="#3b2a22", width=6 * S)
for x, h in [(80, 210), (170, 260), (260, 190), (340, 240), (430, 170), (520, 150), (610, 120)]:
    pine(x, lake_top + 30, h)

# Traits de crayon : contours appuyés puis légers (la pression du stylet).
def stroke(points, w0, w1, color):
    for i in range(len(points) - 1):
        t = i / max(1, len(points) - 2)
        w = w0 + (w1 - w0) * math.sin(math.pi * t) if w1 > w0 else w0
        (x0, y0), (x1, y1) = points[i], points[i + 1]
        d.line([(x0 * S, y0 * S), (x1 * S, y1 * S)], fill=color, width=max(1, int(w * S)))
        d.ellipse([(x1 - w / 2) * S, (y1 - w / 2) * S, (x1 + w / 2) * S, (y1 + w / 2) * S], fill=color)
for k in range(5):
    pts = [(x, 300 + k * 18 + 25 * math.sin(x / 90 + k)) for x in range(120 + k * 30, 620 + k * 20, 12)]
    stroke(pts, 1.5, 4.5, "#ffffff")
# Un trait en cours, plus foncé, au bord du lac.
pts = [(820 + i * 10, lake_top + 18 + 10 * math.sin(i / 3)) for i in range(40)]
stroke(pts, 2, 9, "#1d2a3a")

img = img.resize((W, H), Image.LANCZOS)
img.save(sys.argv[1])
