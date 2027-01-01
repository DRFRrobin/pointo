import { test } from "node:test";
import assert from "node:assert/strict";
import { MODES, libelleMode, quand, filtrerDiscussions, etatModification, texteUsage, usageTotal } from "./assistant.js";

test("trois modes, « À confirmer » par défaut", () => {
  assert.deepEqual(MODES.map(([m]) => m), ["manuel", "automatique", "desactive"]);
  assert.equal(libelleMode("automatique"), "Automatique");
  assert.equal(libelleMode(undefined), "À confirmer");
});

test("date courte d'une discussion", () => {
  const maintenant = new Date(2026, 11, 2, 19, 0);
  assert.equal(quand("2026-12-02 18:03:40", maintenant), "18 h 03");
  assert.equal(quand("2026-11-28 10:15:00", maintenant), "28 nov.");
  assert.equal(quand("2025-01-05 10:15:00", maintenant), "5 janv. 2025");
  assert.equal(quand("", maintenant), "");
});

test("recherche dans les discussions, sans accents", () => {
  const liste = [{ titre: "Dépenses de Noël" }, { titre: "Ticket Carrefour" }];
  assert.deepEqual(filtrerDiscussions(liste, "noel"), [liste[0]]);
  assert.deepEqual(filtrerDiscussions(liste, "  "), liste);
});

import { grouperParDate, messageAttente } from "./assistant.js";
import { markdown, enLigne, texteBrut } from "./markdown.js";

test("discussions groupées par date, comme dans ChatGPT", () => {
  const maintenant = new Date(2026, 11, 2, 19, 0);
  const liste = [
    { id: 1, modifie_le: "2026-12-02 18:00:00" },
    { id: 2, modifie_le: "2026-12-01 09:00:00" },
    { id: 3, modifie_le: "2026-11-28 10:00:00" },
    { id: 4, modifie_le: "2026-11-10 10:00:00" },
    { id: 5, modifie_le: "2026-06-10 10:00:00" },
    { id: 6, modifie_le: "2025-06-10 10:00:00" },
  ];
  const g = grouperParDate(liste, maintenant);
  assert.deepEqual(g.map((x) => x.titre), ["Aujourd'hui", "Hier", "7 derniers jours", "30 derniers jours", "Juin", "Juin 2025"]);
  assert.deepEqual(g[0].discussions.map((d) => d.id), [1]);
  assert.deepEqual(grouperParDate([], maintenant), []);
});

test("message d'attente qui évolue", () => {
  assert.equal(messageAttente(2, true), "Pointo lit le ticket");
  assert.equal(messageAttente(2), "Pointo réfléchit");
  assert.equal(messageAttente(12), "Pointo consulte vos comptes");
  assert.match(messageAttente(45), /prend son temps/);
});

test("Markdown : le HTML du modèle est toujours échappé", () => {
  const h = markdown('<img src=x onerror="alert(1)"> **gras**');
  assert.ok(!h.includes("<img"));
  assert.ok(h.includes("&lt;img"));
  assert.ok(h.includes("<strong>gras</strong>"));
  assert.equal(enLigne("`<b>`"), "<code>&lt;b&gt;</code>");
  assert.equal(enLigne("[site](javascript:alert(1))"), "site");
});

test("Markdown : listes, titres, tableaux, code", () => {
  assert.equal(markdown("- un\n- *deux*"), "<ul><li>un</li><li><em>deux</em></li></ul>");
  assert.equal(markdown("1. a\n2. b"), "<ol><li>a</li><li>b</li></ol>");
  assert.equal(markdown("## Bilan"), "<h4>Bilan</h4>");
  assert.equal(markdown("Ligne 1\nLigne 2\n\nAutre"), "<p>Ligne 1<br>Ligne 2</p><p>Autre</p>");
  const t = markdown("| Mois | Total |\n|---|---:|\n| Nov. | 12,00 € |");
  assert.ok(t.includes("<th>Mois</th>"));
  assert.ok(t.includes('<td style="text-align:right">12,00 €</td>'));
  assert.equal(markdown("```\nx < 1\n```"), "<pre><code>x &lt; 1</code></pre>");
  // Montants et signes courants ne deviennent pas de l'italique.
  assert.equal(markdown("2 * 3 = 6"), "<p>2 * 3 = 6</p>");
  assert.equal(markdown("Loisirs : Restaurants_2026"), "<p>Loisirs : Restaurants_2026</p>");
});

test("texte copié sans marques Markdown", () => {
  assert.equal(texteBrut("## Titre\n**186,40 €** en `restaurants`"), "Titre\n186,40 € en restaurants");
});

import { nomPiece } from "./assistant.js";
test("nom affiché d'une photo du téléphone", () => {
  const annee = new Date().getFullYear();
  assert.equal(nomPiece(`C:\\Pointo\\tickets-assistant\\ticket-telephone-${annee}1209-134512-01.jpg`), "Photo du téléphone, 9 déc. à 13:45");
  assert.equal(nomPiece("/x/ticket-telephone-20200301-080000-02.png"), "Photo du téléphone, 1 mars 2020 à 08:00");
  assert.equal(nomPiece("/x/ticket-telephone-20200301-080000-03.pdf"), "PDF du téléphone, 1 mars 2020 à 08:00");
  assert.equal(iconePiece("/x/ticket-telephone-20200301-080000-03.pdf"), "document");
  assert.equal(nomPiece("C:\\Photos\\carrefour.jpg"), "carrefour.jpg");
  assert.equal(nomPiece(null), "");
});

import { pieceAcceptee, iconePiece, questionParDefaut } from "./assistant.js";

test("un PDF se joint à la discussion comme une photo de ticket", () => {
  assert.ok(pieceAcceptee("C:\\Factures\\EDF novembre.PDF"));
  assert.ok(pieceAcceptee("/x/carrefour.jpeg"));
  assert.ok(!pieceAcceptee("C:\\Relevés\\releve.ofx"));
  assert.ok(!pieceAcceptee(null));
  assert.equal(iconePiece("facture.pdf"), "document");
  assert.equal(iconePiece("ticket.jpg"), "ticket");
  assert.equal(messageAttente(5, "C:\\facture.pdf"), "Pointo lit le document");
  assert.equal(messageAttente(5, "C:\\ticket.jpg"), "Pointo lit le ticket");
  assert.match(questionParDefaut("facture.pdf"), /document PDF/);
  assert.match(questionParDefaut("ticket.jpg"), /ticket de caisse/);
});

test("balisage d'appel d'outil jamais affiché (réponse de la 0.1.98 après un PDF)", async () => {
  const { sansBalisageOutils } = await import("./assistant.js");
  const capture = `<parameter name="chercher_tiers">
<parameter name="texte">Bip&Go</parameter>
</invoke>
<invoke name="chercher_operations">
<parameter name="texte">Bip</parameter>
<parameter name="du">2026-10-01</parameter>
<parameter name="limite">50</parameter>
</invoke>`;
  assert.equal(sansBalisageOutils(capture), "");
  assert.equal(
    sansBalisageOutils(`Je regarde.\n\n<ns:function_calls><ns:invoke name="x"><ns:parameter name="a">1</ns:parameter></ns:invoke></ns:function_calls>\n\nFin.`),
    "Je regarde.\n\nFin.",
  );
  const normal = "Le solde est **positif** : a < b, <b>gras</b>.";
  assert.equal(sansBalisageOutils(normal), normal);
  assert.equal(sansBalisageOutils(null), "");
});

test("modifier un message envoyé : possible, bloqué par une modification appliquée ensuite, ou impossible", () => {
  const msg = (historique_avant, statut) => ({ historique_avant, actions: statut ? [{ statut }] : [] });
  const fil = [msg(0), msg(2, "appliquee"), msg(4, "proposee")];
  assert.equal(etatModification(fil, 0), "bloque");
  assert.equal(etatModification(fil, 1), "bloque");
  assert.equal(etatModification(fil, 2), "possible");
  assert.equal(etatModification([msg(0, "annulee"), msg(2)], 0), "possible");
  // Discussion enregistrée avant « Modifier » (pas de point de reprise), ou message disparu.
  assert.equal(etatModification([msg(null)], 0), "impossible");
  assert.equal(etatModification([], 3), "impossible");
});

test("usage de l'IA : jetons, coût si connu, total de la discussion", () => {
  const a = { entree: 12000, sortie: 400, cout_micro_usd: 56000 };
  const b = { entree: 100, sortie: 10, cout_micro_usd: null };
  assert.equal(texteUsage(a), "≈ 12 400 jetons, 0,06 $");
  assert.equal(texteUsage(b), "≈ 110 jetons");
  assert.equal(usageTotal([{ usage: a }, { usage: null }]), null);
  assert.equal(usageTotal([{ usage: a }, { usage: a }]).cout_micro_usd, 112000);
  assert.equal(usageTotal([{ usage: a }, { usage: b }]).cout_micro_usd, null);
});
