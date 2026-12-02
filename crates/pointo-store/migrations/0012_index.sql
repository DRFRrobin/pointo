-- Index de performance (aucune donnée modifiée). Sans eux, plusieurs lectures et chaque
-- suppression d'opération parcouraient toute la table `operation` :
-- * les clés étrangères vers `operation` (ventilation_source, operation_liee,
--   piece_jointe.operation_id) sont vérifiées à chaque suppression d'opération ;
-- * nombre d'usages des tiers et catégories, dernière catégorie d'un tiers (import),
--   date du dernier import d'un compte, prochain numéro de chèque, virements, échéances,
--   rapprochements, pile d'annulation.
-- (`operation.rapprochement_id`, dense, n'est pas indexé : il ne sert qu'à annuler un
-- rapprochement, opération rare ; l'index grossirait le fichier pour rien.)
-- Les index partiels (WHERE … IS NOT NULL) ne coûtent que pour les lignes concernées.
CREATE INDEX operation_tiers ON operation(tiers_id) WHERE tiers_id IS NOT NULL;
CREATE INDEX operation_categorie ON operation(categorie_id) WHERE categorie_id IS NOT NULL;
CREATE INDEX operation_import ON operation(import_id, compte_id) WHERE import_id IS NOT NULL;
CREATE INDEX operation_virement ON operation(virement_id) WHERE virement_id IS NOT NULL;
CREATE INDEX operation_echeance ON operation(echeance_id) WHERE echeance_id IS NOT NULL;
CREATE INDEX operation_ventilation_source ON operation(ventilation_source)
    WHERE ventilation_source IS NOT NULL;
CREATE INDEX operation_cheque ON operation(compte_id) WHERE moyen_paiement = 'cheque';
CREATE INDEX ligne_ventilation_categorie ON ligne_ventilation(categorie_id)
    WHERE categorie_id IS NOT NULL;
CREATE INDEX ligne_ventilation_operation_liee ON ligne_ventilation(operation_liee)
    WHERE operation_liee IS NOT NULL;
CREATE INDEX piece_jointe_operation ON piece_jointe(operation_id);
CREATE INDEX rapprochement_compte ON rapprochement(compte_id);
CREATE INDEX annuler_journal_pile ON annuler_journal(pile, lot);
