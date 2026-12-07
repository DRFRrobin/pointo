// Notifications en bas à droite (App.svelte) au-dessus d'une fenêtre modale native.
// Une <dialog> ouverte par showModal() passe dans la « couche du dessus » du navigateur, avec son
// fond flouté : aucun z-index ne peut la dépasser. Pendant la fenêtre « Chargement… » (téléchargement
// d'une mise à jour…), la zone des notifications y passe aussi, juste après elle, en popover
// manuel : elle reste nette par-dessus le flou. Elle redescend dès que la fenêtre se referme.

let zone = null;

/** Zone `.notifs` d'App.svelte. */
export function enregistrerZoneNotifs(element) {
  zone = element;
  return () => {
    if (zone === element) zone = null;
  };
}

/** `true` : notifications au-dessus de la dernière fenêtre modale ouverte ; `false` : retour à la normale. */
export function notifsAuPremierPlan(oui) {
  if (!zone || typeof zone.showPopover !== "function") return;
  const ouverte = zone.hasAttribute("popover") && zone.matches(":popover-open");
  if (oui) {
    zone.setAttribute("popover", "manual");
    // Repasser en dernier dans la couche du dessus : au-dessus de la fenêtre qui vient de s'ouvrir.
    if (ouverte) zone.hidePopover();
    zone.showPopover();
  } else if (zone.hasAttribute("popover")) {
    if (ouverte) zone.hidePopover();
    zone.removeAttribute("popover");
  }
}
