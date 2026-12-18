// Copies de reprise de Pointo en ligne, gardées dans le navigateur (IndexedDB) : sur un téléphone,
// le système peut fermer la page à tout moment, et le navigateur ne peut pas réécrire le fichier.
// Le contenu est celui du fichier .pointo : chiffré s'il a un mot de passe. Rien n'est envoyé.
const TABLE = "reprises";
const GARDEES = 3;

async function operation(mode, agir) {
  const base = await new Promise((ok, ko) => {
    const r = indexedDB.open("pointo", 1);
    r.onupgradeneeded = () => r.result.createObjectStore(TABLE, { keyPath: "id" });
    r.onsuccess = () => ok(r.result);
    r.onerror = () => ko(r.error);
  });
  try {
    return await new Promise((ok, ko) => {
      const t = base.transaction(TABLE, mode);
      const demande = agir(t.objectStore(TABLE));
      t.oncomplete = () => ok(demande?.result);
      t.onerror = t.onabort = () => ko(t.error);
    });
  } finally {
    base.close();
  }
}

/** Copies à oublier après avoir gardé `id` : jamais une copie pas encore enregistrée dans un fichier. */
export function aRetirer(copies, id) {
  const gardee = copies.find((c) => c.id === id);
  const sures = copies.filter((c) => c.enregistre && c.id !== id).sort((a, b) => b.date - a.date);
  const autres = sures.filter((c) => c.nom !== gardee?.nom);
  return [...sures.filter((c) => c.nom === gardee?.nom), ...autres.slice(GARDEES - 1)].map((c) => c.id);
}

/** Copies gardées, la plus récente d'abord : { id, nom, date, enregistre, octets }. */
export async function listerCopies() {
  return ((await operation("readonly", (t) => t.getAll())) ?? []).sort((a, b) => b.date - a.date);
}
export const oublierCopie = (id) => operation("readwrite", (t) => t.delete(id));
export async function garderCopie(copie) {
  await operation("readwrite", (t) => t.put({ ...copie, date: Date.now() }));
  for (const id of aRetirer(await listerCopies(), copie.id)) await oublierCopie(id);
}
