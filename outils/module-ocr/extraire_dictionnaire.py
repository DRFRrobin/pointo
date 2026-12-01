"""Écrit l'alphabet du modèle de lecture (PostProcess.character_dict de inference.yml), un
caractère par ligne, comme l'attend pointo-ocr."""
import sys

import yaml

with open(sys.argv[1], encoding="utf-8") as f:
    config = yaml.safe_load(f)
caracteres = config["PostProcess"]["character_dict"]
with open(sys.argv[2], "w", encoding="utf-8", newline="\n") as f:
    for c in caracteres:
        f.write(f"{c}\n")
print(f"{len(caracteres)} caractères")
