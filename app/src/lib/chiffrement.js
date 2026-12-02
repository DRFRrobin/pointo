// Méthodes de protection d'un fichier de comptes (chiffrement SQLCipher, AES-256).
export const METHODES = [
  { code: null, titre: "Aucune protection", texte: "Le fichier s'ouvre directement. À réserver à un PC dont vous êtes le seul utilisateur.", mdp: false, cle: false },
  { code: "mot_de_passe", titre: "Mot de passe", texte: "Demandé à chaque ouverture. Sans lui, personne ne peut lire le fichier, pas même Pointo : notez-le en lieu sûr.", mdp: true, cle: false },
  { code: "mot_de_passe_memorise", titre: "Mot de passe mémorisé sur ce PC", texte: "Gardé par le gestionnaire d'identifiants de Windows : rien à taper sur ce PC, mais une copie du fichier (clé USB, nuage, PC volé) reste illisible sans le mot de passe.", mdp: true, cle: false },
  { code: "fichier_cle", titre: "Fichier-clé", texte: "Un petit fichier secret, rangé par exemple sur une clé USB, remplace le mot de passe : sans lui, le fichier ne s'ouvre pas.", mdp: false, cle: true },
  { code: "mot_de_passe_et_fichier_cle", titre: "Mot de passe et fichier-clé", texte: "Le plus sûr : il faut les deux pour ouvrir le fichier.", mdp: true, cle: true },
];

export const MOT_DE_PASSE_MIN = 6;

export const methode = (code) => METHODES.find((m) => m.code === code) ?? METHODES[0];

/** Message d'erreur si la saisie ne convient pas à la méthode, sinon "". */
export function verifierSaisie(code, secret, confirmation) {
  const m = methode(code);
  if (m.mdp) {
    if ((secret.mot_de_passe ?? "").length < MOT_DE_PASSE_MIN) return `Le mot de passe doit faire au moins ${MOT_DE_PASSE_MIN} caractères.`;
    if (confirmation !== undefined && confirmation !== secret.mot_de_passe) return "Les deux mots de passe ne sont pas identiques.";
  }
  if (m.cle && !secret.fichier_cle) return "Choisissez ou créez un fichier-clé.";
  return "";
}

/** Vrai si une erreur d'ouverture vient d'un fichier protégé. */
export const erreurProtege = (e) => /protégé par un mot de passe|mot de passe incorrect/i.test(String(e));
