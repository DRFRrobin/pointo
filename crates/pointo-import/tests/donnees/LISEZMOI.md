# Relevés de test

Ces fichiers sont **entièrement synthétiques** : le dépôt est public, aucune donnée bancaire réelle
n'y est conservée. Ils reproduisent la **structure** des exports du Crédit Mutuel et de Microsoft Money :

- `cm_comptes.ofx` : OFX 1.02 SGML, quatre comptes (`STMTTRNRS`), `ACCTTYPE CHECKING` même pour un livret, FITID de 9 à 10 caractères avec `@ $ % # _`, deux opérations à 0,00, solde disponible (`AVAILBAL`) à 0,00, libellés tronqués à 32 caractères ;
- `cm_compte.ofx` : le premier compte seul ;
- `cm_compte.csv` : le même compte en CSV (`;`, virgule décimale, Windows-1252, CRLF, colonne `Solde`) ;
- `money_export_fictif.qif` : export QIF de Microsoft Money d'un compte courant (CRLF, dates `JJ/MM'AAAA`, séparateur de milliers `1,234.56`, « Solde initial » en tête avec `CX` et la catégorie `[Nom du compte]`, libellés seuls dans `P`, sans catégorie, achats identiques le même jour).

Les noms, numéros de compte, libellés, montants et identifiants sont inventés. Ne jamais ajouter ici un relevé réel, même « nettoyé à la main ».
