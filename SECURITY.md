# Sécurité

## Versions suivies

Seule la [dernière version publiée](https://github.com/DRFRrobin/pointo/releases/latest) reçoit
des corrections de sécurité. Mettez Pointo à jour avant de signaler un problème.

## Signaler une faille

**Ne décrivez pas la faille dans un ticket public.**

1. Ouvrez l'onglet [Security](https://github.com/DRFRrobin/pointo/security) du dépôt, puis
   « Report a vulnerability ». Votre message reste privé.
2. Si ce bouton n'apparaît pas, ouvrez un [ticket](https://github.com/DRFRrobin/pointo/issues/new)
   qui demande seulement un contact privé, sans aucun détail sur la faille.

Indiquez la version de Pointo et de Windows, les étapes pour reproduire, et ce qu'un attaquant
pourrait obtenir.

Ne joignez jamais de fichier `.pointo`, de relevé bancaire, de mot de passe ou de clé d'API réels :
fabriquez un exemple avec des données inventées.

Pointo est un projet bénévole : aucun délai de réponse n'est garanti. Merci de laisser le temps
de publier une correction avant de rendre la faille publique.

## Ce qui nous intéresse en priorité

- Un fichier `.pointo`, un relevé, un fichier Money, une image ou un PDF piégé qui exécute du code,
  écrit ailleurs sur le PC ou envoie des données.
- Le chiffrement du fichier et la mémorisation du mot de passe.
- La mise à jour automatique et le module OCR téléchargé (signatures, empreintes).
- Le serveur MCP, et ce que l'IA peut lire ou modifier sans votre accord.
- L'envoi de photos depuis le téléphone et Pointo en ligne.

L'avertissement de Windows SmartScreen à l'installation est connu : les fichiers ne sont pas encore
signés par un certificat de code.
