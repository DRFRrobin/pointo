# Relevés de test

Ces fichiers sont **entièrement synthétiques** : le dépôt est public, aucune donnée bancaire réelle
n'y est conservée. Ils reproduisent la **structure** des exports du Crédit Mutuel :

- `cm_comptes.ofx` : OFX 1.02 SGML, quatre comptes (`STMTTRNRS`), `ACCTTYPE CHECKING` même pour un livret, FITID de 9 à 10 caractères avec `@ $ % # _`, deux opérations à 0,00, solde disponible (`AVAILBAL`) à 0,00, libellés tronqués à 32 caractères ;
- `cm_compte.ofx` : le premier compte seul ;
- `cm_compte.csv` : le même compte en CSV (`;`, virgule décimale, Windows-1252, CRLF, colonne `Solde`).

Les noms, numéros de compte, libellés, montants et identifiants sont inventés. Ne jamais ajouter ici un relevé réel, même « nettoyé à la main ».
