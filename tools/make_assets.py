#!/usr/bin/env python3
"""Gera assets/print.png e assets/demo.gif (820x460): a ponte provisória
com andaime sobre o rio; as 10 pranchas da demo (expand/backfill/
transição/contract) são colocadas uma a uma no GIF."""
from PIL import Image, ImageDraw, ImageFont
import os

RAIZ = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
W, H = 820, 460
FASES = ["expand", "expand", "transicao", "transicao", "contract",
         "expand", "backfill", "contract", "transicao", "contract"]
CORES = {"expand": (76, 149, 108), "backfill": (224, 164, 88),
         "transicao": (91, 142, 125), "contract": (179, 38, 30)}


def fonte(tam, negrito=False):
    nome = ("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf" if negrito
            else "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf")
    return ImageFont.truetype(nome, tam) if os.path.exists(nome) \
        else ImageFont.load_default()


def cena(pranchas=99):
    img = Image.new("RGB", (W, H), (188, 217, 234))
    d = ImageDraw.Draw(img)
    # rio
    d.rectangle([0, 290, W, H], fill=(95, 151, 176))
    for i in range(5):
        y = 318 + i * 28
        for x in range(-40, W, 120):
            d.arc([x, y, x + 110, y + 22], 0, 180, fill=(168, 207, 224), width=3)
    # margens
    d.polygon([(0, 250), (120, 222), (120, H), (0, H)], fill=(138, 127, 99))
    d.polygon([(W, 250), (700, 222), (700, H), (W, H)], fill=(138, 127, 99))
    d.text((60, 262), "schema\nvelho", font=fonte(14, True),
           fill=(253, 248, 236), anchor="mm", align="center")
    d.text((760, 262), "schema\nnovo", font=fonte(14, True),
           fill=(253, 248, 236), anchor="mm", align="center")
    # andaimes
    for cx in (250, 410, 570):
        d.line([cx - 42, 420, cx - 42, 232], fill=(109, 117, 124), width=7)
        d.line([cx + 42, 420, cx + 42, 232], fill=(109, 117, 124), width=7)
        d.line([cx - 42, 420, cx + 42, 232], fill=(109, 117, 124), width=4)
        d.line([cx + 42, 420, cx - 42, 232], fill=(109, 117, 124), width=4)
        d.line([cx - 42, 326, cx + 42, 326], fill=(109, 117, 124), width=5)
    # pranchas
    for i, fase in enumerate(FASES):
        if i >= pranchas:
            break
        x = 120 + i * 58
        d.rectangle([x, 214, x + 54, 234], fill=CORES[fase],
                    outline=(92, 74, 47), width=2)
        d.ellipse([x + 17, 182, x + 37, 202], fill=(253, 248, 236),
                  outline=(92, 74, 47), width=2)
        d.text((x + 27, 192), str(i + 1), font=fonte(13, True),
               fill=(34, 51, 59), anchor="mm")
    # letreiro + placa de obra
    d.rounded_rectangle([150, 24, 670, 104], 8, fill=(253, 248, 236),
                        outline=(92, 74, 47), width=3)
    d.text((410, 52), "ARA 779 · Migrações Seguras", font=fonte(27, True),
           fill=(34, 51, 59), anchor="mm")
    d.text((410, 84), "ponte provisória expand–contract · pedidos, 2,5 mi de linhas",
           font=fonte(15), fill=(92, 74, 47), anchor="mm")
    d.rounded_rectangle([150, 122, 670, 158], 5, fill=(242, 196, 28),
                        outline=(34, 51, 59), width=3)
    d.text((410, 140), "nota do plano original 35/100 · lock total ~25 ms",
           font=fonte(15, True), fill=(34, 51, 59), anchor="mm")
    d.text((410, 440), "obra local em 127.0.0.1:7790 — o tráfego não fecha",
           font=fonte(14), fill=(253, 248, 236), anchor="mm")
    return img


def main():
    os.makedirs(os.path.join(RAIZ, "assets"), exist_ok=True)
    cena().save(os.path.join(RAIZ, "assets", "print.png"))
    quadros = [cena(round(q * 10 / 11)) for q in range(12)]
    quadros[0].save(os.path.join(RAIZ, "assets", "demo.gif"), save_all=True,
                    append_images=quadros[1:], duration=200, loop=0)
    print("print.png e demo.gif gerados")


if __name__ == "__main__":
    main()
