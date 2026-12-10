// Libellés des boutons et du menu de la fenêtre (barre bleue), avec les mots de Windows dans
// chaque langue (« Niveau inférieur », « Restore Down »…). Ils ne passent pas par les
// dictionnaires de lib/langues : « Réduire » y signifie déjà « replier la barre latérale »
// (Collapse, Einklappen…), alors qu'ici c'est « Minimize ». Zone marquée translate="no".

export const LIBELLES_FENETRE = {
  fr: { reduire: "Réduire", agrandir: "Agrandir", niveauInferieur: "Niveau inférieur", fermer: "Fermer", restaurer: "Restaurer", fenetre: "Fenêtre" },
  en: { reduire: "Minimize", agrandir: "Maximize", niveauInferieur: "Restore Down", fermer: "Close", restaurer: "Restore", fenetre: "Window" },
  es: { reduire: "Minimizar", agrandir: "Maximizar", niveauInferieur: "Restaurar", fermer: "Cerrar", restaurer: "Restaurar", fenetre: "Ventana" },
  pt: { reduire: "Minimizar", agrandir: "Maximizar", niveauInferieur: "Restaurar", fermer: "Fechar", restaurer: "Restaurar", fenetre: "Janela" },
  ro: { reduire: "Minimizare", agrandir: "Maximizare", niveauInferieur: "Restabilire", fermer: "Închidere", restaurer: "Restabilire", fenetre: "Fereastră" },
  de: { reduire: "Minimieren", agrandir: "Maximieren", niveauInferieur: "Verkleinern", fermer: "Schließen", restaurer: "Wiederherstellen", fenetre: "Fenster" },
  it: { reduire: "Riduci a icona", agrandir: "Ingrandisci", niveauInferieur: "Ripristina", fermer: "Chiudi", restaurer: "Ripristina", fenetre: "Finestra" },
  nl: { reduire: "Minimaliseren", agrandir: "Maximaliseren", niveauInferieur: "Vorige grootte", fermer: "Sluiten", restaurer: "Vorige grootte", fenetre: "Venster" },
};

/** Libellés pour une langue (le français si elle est inconnue). */
export const libellesFenetre = (langue) => LIBELLES_FENETRE[langue] ?? LIBELLES_FENETRE.fr;
