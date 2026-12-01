"""Fabrique une photo de ticket de caisse pour l'essai réel du module : texte à chasse fixe,
légèrement penché, flou et bruité, sur papier pâle. Écrit l'image et le résultat attendu
(« total;date;commerçant ») pour le test `lecture_reelle_d_un_ticket`."""
import random
import sys

from PIL import Image, ImageDraw, ImageFilter, ImageFont

LIGNES = [
    ("SUPER PRIMEUR", True),
    ("12 RUE DES LILAS", False),
    ("75011 PARIS", False),
    ("TEL 01 43 55 22 10", False),
    ("", False),
    ("POMMES GOLDEN          2,35", False),
    ("PAIN COMPLET           1,20", False),
    ("LAIT DEMI-ECREME       0,95", False),
    ("FROMAGE COMTE          6,40", False),
    ("", False),
    ("TOTAL TTC             10,90 EUR", True),
    ("CB SANS CONTACT       10,90", False),
    ("TVA 5,5%               0,57", False),
    ("", False),
    ("28/11/2026 14:32  CAISSE 3", False),
    ("MERCI DE VOTRE VISITE", False),
]

random.seed(4)
police = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"
grasse = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf"
taille = 30
largeur, hauteur = 760, 80 + len(LIGNES) * 46
image = Image.new("L", (largeur, hauteur), 238)
dessin = ImageDraw.Draw(image)
for i, (texte, gras) in enumerate(LIGNES):
    f = ImageFont.truetype(grasse if gras else police, taille)
    dessin.text((40, 40 + i * 46), texte, fill=random.randint(30, 70), font=f)
image = image.rotate(1.2, resample=Image.BICUBIC, expand=True, fillcolor=200)
image = image.filter(ImageFilter.GaussianBlur(0.8))
bruit = Image.effect_noise(image.size, 12)
image = Image.blend(image, bruit, 0.08)
image.convert("RGB").save(sys.argv[1], quality=88)
print("1090;2026-11-28;Super Primeur")
