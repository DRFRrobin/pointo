# Signer les programmes Windows

Le workflow **Release** sait signer `pointo.exe`, le désinstallateur, les deux installateurs et la version portable. **Il ne le fait que si les secrets ci-dessous existent.** Sans eux, la publication se fait comme avant, non signée.

Cette signature est différente de celle de la [mise à jour automatique](MISE_A_JOUR.md) : les deux sont utiles et s'ajoutent.

> La signature affiche un éditeur vérifié à la place de « Éditeur inconnu ». SmartScreen peut encore avertir au début, le temps que le certificat se fasse une réputation.

## Quelle offre choisir

Prix et conditions relevés le 1er janvier 2027, hors taxes, à revérifier avant d'acheter.

| Offre | Pour qui | Prix | Dans Pointo |
|---|---|---|---|
| [SSL.com, certificat IV](https://ssl.com/products/software-integrity/code-signing/iv/) + [eSigner](https://ssl.com/guide/esigner-pricing-for-code-signing/) | Un particulier, avec une pièce d'identité | 129 $/an + 180 $/an pour 240 signatures, puis 1 $ par signature | **Prêt** |
| [Azure Artifact Signing](https://learn.microsoft.com/azure/trusted-signing/quickstart) | En Europe, **une organisation seulement** (les particuliers doivent être aux États-Unis ou au Canada) | Abonnement mensuel, 5 000 signatures par mois | **Prêt** |
| [SignPath Foundation](https://signpath.org/terms) | Un logiciel libre accepté par la fondation | Gratuit | À ajouter : chaque version doit être approuvée à la main et le site doit afficher une « Code signing policy » |
| [Certum Open Source](https://shop.certum.eu/open-source-code-signing-on-simplysign.html) | Un auteur de logiciel libre | À voir sur leur site | Non prévu |

**Conseil** : demandez d'abord SignPath ([formulaire](https://signpath.org/apply)), gratuit et fait pour les logiciels libres. Si c'est refusé, prenez SSL.com. Azure n'a d'intérêt que si vous avez une entreprise ou une association.

**Attention au nombre de signatures** : une version de Pointo en consomme plusieurs (au moins six : le programme pour chaque installateur, le désinstallateur, les deux installateurs, la portable). Avec SSL.com, publier plusieurs versions par semaine dépasse vite le forfait.

## Secrets à fournir

Dans GitHub : réglages du dépôt → **Secrets and variables** → **Actions** → **New repository secret**. Ne les envoyez jamais par message et ne les mettez jamais dans le dépôt.

### Avec SSL.com (3 secrets)

| Secret | Où le trouver |
|---|---|
| `SSL_UTILISATEUR` | Identifiant du compte SSL.com |
| `SSL_MOT_DE_PASSE` | Mot de passe du compte SSL.com |
| `SSL_TOTP` | Code secret donné à l'inscription du certificat à eSigner, avec le QR code (pas le code à 6 chiffres) |

### Avec Azure Artifact Signing (6 secrets)

| Secret | Où le trouver |
|---|---|
| `AZURE_TENANT_ID` | Microsoft Entra ID → Vue d'ensemble |
| `AZURE_CLIENT_ID` | Inscription d'application créée pour Pointo |
| `AZURE_CLIENT_SECRET` | Même page → Certificats et secrets (il expire : notez la date) |
| `AZURE_ARTIFACT_SIGNING_ENDPOINT` | Adresse de la région, ex. `https://weu.codesigning.azure.net` |
| `AZURE_ARTIFACT_SIGNING_ACCOUNT` | Nom du compte Artifact Signing |
| `AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE` | Nom du profil de certificat (type Public Trust) |

L'application doit avoir, sur le compte Artifact Signing, le rôle qui permet de signer avec un profil de certificat (« Certificate Profile Signer »).

## Première version signée

1. Ajoutez les secrets.
2. Onglet **Actions** → **Release** → **Run workflow**, avec le tag de la version et **« publier » décoché** : la release reste en brouillon.
3. Téléchargez le `setup.exe` du brouillon : clic droit → **Propriétés** → **Signatures numériques** doit montrer votre nom.
4. Si tout va bien, publiez le brouillon. Les versions suivantes sont signées automatiquement.

La signature réelle n'a pas encore pu être essayée, faute de certificat : ne sautez pas cet essai.

## Si quelque chose ne va pas

- **Un secret manque** : la version sort non signée, avec un avertissement dans le journal du workflow.
- **Tous les secrets sont là mais la signature échoue** (certificat expiré, mot de passe changé) : rien n'est publié, la release reste au plus en brouillon.
- **Suspendre la signature** : créez la *variable* de dépôt `SIGNATURE_WINDOWS` avec la valeur `non` (même page, onglet **Variables**).
- Si les deux services sont configurés, SSL.com est utilisé.
