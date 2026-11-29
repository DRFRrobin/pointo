-- Annuler / rétablir (F-02) : chaque modification d'une table de données écrit dans
-- `annuler_journal` l'instruction SQL qui la défait. La pile (`annuler` ou `refaire`) et le
-- numéro de lot courants sont lus dans `parametre`. Le journal est vidé à chaque ouverture.
-- (Fichier généré une fois depuis le schéma ; une table ajoutée plus tard reçoit ses déclencheurs
-- dans sa propre migration.)
CREATE TABLE annuler_journal (
    seq  INTEGER PRIMARY KEY AUTOINCREMENT,
    pile TEXT    NOT NULL CHECK (pile IN ('annuler', 'refaire')),
    lot  INTEGER NOT NULL,
    sql  TEXT    NOT NULL
);
INSERT INTO parametre (cle, valeur) VALUES ('_pile', 'annuler'), ('_lot', '0');


CREATE TRIGGER annuler_compte_ins AFTER INSERT ON compte BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM compte WHERE id = ' || NEW.id);
END;

CREATE TRIGGER annuler_compte_del AFTER DELETE ON compte BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO compte (id, nom, type, banque, numero, devise, solde_ouverture, date_ouverture, taux_interet_pb, plafond, compte_lie, jour_prelevement, groupe, couleur, notes, ferme) VALUES (' || quote(OLD.id) || ',' || quote(OLD.nom) || ',' || quote(OLD.type) || ',' || quote(OLD.banque) || ',' || quote(OLD.numero) || ',' || quote(OLD.devise) || ',' || quote(OLD.solde_ouverture) || ',' || quote(OLD.date_ouverture) || ',' || quote(OLD.taux_interet_pb) || ',' || quote(OLD.plafond) || ',' || quote(OLD.compte_lie) || ',' || quote(OLD.jour_prelevement) || ',' || quote(OLD.groupe) || ',' || quote(OLD.couleur) || ',' || quote(OLD.notes) || ',' || quote(OLD.ferme) || ')');
END;

CREATE TRIGGER annuler_compte_upd AFTER UPDATE ON compte BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE compte SET ' || 'id = ' || quote(OLD.id) || ', nom = ' || quote(OLD.nom) || ', type = ' || quote(OLD.type) || ', banque = ' || quote(OLD.banque) || ', numero = ' || quote(OLD.numero) || ', devise = ' || quote(OLD.devise) || ', solde_ouverture = ' || quote(OLD.solde_ouverture) || ', date_ouverture = ' || quote(OLD.date_ouverture) || ', taux_interet_pb = ' || quote(OLD.taux_interet_pb) || ', plafond = ' || quote(OLD.plafond) || ', compte_lie = ' || quote(OLD.compte_lie) || ', jour_prelevement = ' || quote(OLD.jour_prelevement) || ', groupe = ' || quote(OLD.groupe) || ', couleur = ' || quote(OLD.couleur) || ', notes = ' || quote(OLD.notes) || ', ferme = ' || quote(OLD.ferme) || ' WHERE id = ' || OLD.id);
END;

CREATE TRIGGER annuler_categorie_ins AFTER INSERT ON categorie BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM categorie WHERE id = ' || NEW.id);
END;

CREATE TRIGGER annuler_categorie_del AFTER DELETE ON categorie BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO categorie (id, parent_id, nom, nature) VALUES (' || quote(OLD.id) || ',' || quote(OLD.parent_id) || ',' || quote(OLD.nom) || ',' || quote(OLD.nature) || ')');
END;

CREATE TRIGGER annuler_categorie_upd AFTER UPDATE ON categorie BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE categorie SET ' || 'id = ' || quote(OLD.id) || ', parent_id = ' || quote(OLD.parent_id) || ', nom = ' || quote(OLD.nom) || ', nature = ' || quote(OLD.nature) || ' WHERE id = ' || OLD.id);
END;

CREATE TRIGGER annuler_tiers_ins AFTER INSERT ON tiers BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM tiers WHERE id = ' || NEW.id);
END;

CREATE TRIGGER annuler_tiers_del AFTER DELETE ON tiers BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO tiers (id, nom, categorie_par_defaut) VALUES (' || quote(OLD.id) || ',' || quote(OLD.nom) || ',' || quote(OLD.categorie_par_defaut) || ')');
END;

CREATE TRIGGER annuler_tiers_upd AFTER UPDATE ON tiers BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE tiers SET ' || 'id = ' || quote(OLD.id) || ', nom = ' || quote(OLD.nom) || ', categorie_par_defaut = ' || quote(OLD.categorie_par_defaut) || ' WHERE id = ' || OLD.id);
END;

CREATE TRIGGER annuler_tiers_libelle_ins AFTER INSERT ON tiers_libelle BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM tiers_libelle WHERE rowid = ' || NEW.rowid);
END;

CREATE TRIGGER annuler_tiers_libelle_del AFTER DELETE ON tiers_libelle BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO tiers_libelle (rowid, tiers_id, libelle) VALUES (' || OLD.rowid || ',' || quote(OLD.tiers_id) || ',' || quote(OLD.libelle) || ')');
END;

CREATE TRIGGER annuler_tiers_libelle_upd AFTER UPDATE ON tiers_libelle BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE tiers_libelle SET ' || 'tiers_id = ' || quote(OLD.tiers_id) || ', libelle = ' || quote(OLD.libelle) || ' WHERE rowid = ' || OLD.rowid);
END;

CREATE TRIGGER annuler_regle_ins AFTER INSERT ON regle BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM regle WHERE id = ' || NEW.id);
END;

CREATE TRIGGER annuler_regle_del AFTER DELETE ON regle BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO regle (id, champ, operateur, valeur, categorie, tiers, priorite) VALUES (' || quote(OLD.id) || ',' || quote(OLD.champ) || ',' || quote(OLD.operateur) || ',' || quote(OLD.valeur) || ',' || quote(OLD.categorie) || ',' || quote(OLD.tiers) || ',' || quote(OLD.priorite) || ')');
END;

CREATE TRIGGER annuler_regle_upd AFTER UPDATE ON regle BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE regle SET ' || 'id = ' || quote(OLD.id) || ', champ = ' || quote(OLD.champ) || ', operateur = ' || quote(OLD.operateur) || ', valeur = ' || quote(OLD.valeur) || ', categorie = ' || quote(OLD.categorie) || ', tiers = ' || quote(OLD.tiers) || ', priorite = ' || quote(OLD.priorite) || ' WHERE id = ' || OLD.id);
END;

CREATE TRIGGER annuler_import_ins AFTER INSERT ON import BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM import WHERE id = ' || NEW.id);
END;

CREATE TRIGGER annuler_import_del AFTER DELETE ON import BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO import (id, date, fichier, empreinte, format, profil, nb_creees, nb_fusionnees, nb_ignorees) VALUES (' || quote(OLD.id) || ',' || quote(OLD.date) || ',' || quote(OLD.fichier) || ',' || quote(OLD.empreinte) || ',' || quote(OLD.format) || ',' || quote(OLD.profil) || ',' || quote(OLD.nb_creees) || ',' || quote(OLD.nb_fusionnees) || ',' || quote(OLD.nb_ignorees) || ')');
END;

CREATE TRIGGER annuler_import_upd AFTER UPDATE ON import BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE import SET ' || 'id = ' || quote(OLD.id) || ', date = ' || quote(OLD.date) || ', fichier = ' || quote(OLD.fichier) || ', empreinte = ' || quote(OLD.empreinte) || ', format = ' || quote(OLD.format) || ', profil = ' || quote(OLD.profil) || ', nb_creees = ' || quote(OLD.nb_creees) || ', nb_fusionnees = ' || quote(OLD.nb_fusionnees) || ', nb_ignorees = ' || quote(OLD.nb_ignorees) || ' WHERE id = ' || OLD.id);
END;

CREATE TRIGGER annuler_taux_change_ins AFTER INSERT ON taux_change BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM taux_change WHERE rowid = ' || NEW.rowid);
END;

CREATE TRIGGER annuler_taux_change_del AFTER DELETE ON taux_change BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO taux_change (rowid, devise, date, taux_micro) VALUES (' || OLD.rowid || ',' || quote(OLD.devise) || ',' || quote(OLD.date) || ',' || quote(OLD.taux_micro) || ')');
END;

CREATE TRIGGER annuler_taux_change_upd AFTER UPDATE ON taux_change BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE taux_change SET ' || 'devise = ' || quote(OLD.devise) || ', date = ' || quote(OLD.date) || ', taux_micro = ' || quote(OLD.taux_micro) || ' WHERE rowid = ' || OLD.rowid);
END;

CREATE TRIGGER annuler_rapprochement_ins AFTER INSERT ON rapprochement BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM rapprochement WHERE id = ' || NEW.id);
END;

CREATE TRIGGER annuler_rapprochement_del AFTER DELETE ON rapprochement BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO rapprochement (id, compte_id, date_releve, solde_debut, solde_fin, date_cloture, ajustement_id) VALUES (' || quote(OLD.id) || ',' || quote(OLD.compte_id) || ',' || quote(OLD.date_releve) || ',' || quote(OLD.solde_debut) || ',' || quote(OLD.solde_fin) || ',' || quote(OLD.date_cloture) || ',' || quote(OLD.ajustement_id) || ')');
END;

CREATE TRIGGER annuler_rapprochement_upd AFTER UPDATE ON rapprochement BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE rapprochement SET ' || 'id = ' || quote(OLD.id) || ', compte_id = ' || quote(OLD.compte_id) || ', date_releve = ' || quote(OLD.date_releve) || ', solde_debut = ' || quote(OLD.solde_debut) || ', solde_fin = ' || quote(OLD.solde_fin) || ', date_cloture = ' || quote(OLD.date_cloture) || ', ajustement_id = ' || quote(OLD.ajustement_id) || ' WHERE id = ' || OLD.id);
END;

CREATE TRIGGER annuler_virement_ins AFTER INSERT ON virement BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM virement WHERE id = ' || NEW.id);
END;

CREATE TRIGGER annuler_virement_del AFTER DELETE ON virement BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO virement (id, operation_sortie_id, operation_entree_id) VALUES (' || quote(OLD.id) || ',' || quote(OLD.operation_sortie_id) || ',' || quote(OLD.operation_entree_id) || ')');
END;

CREATE TRIGGER annuler_virement_upd AFTER UPDATE ON virement BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE virement SET ' || 'id = ' || quote(OLD.id) || ', operation_sortie_id = ' || quote(OLD.operation_sortie_id) || ', operation_entree_id = ' || quote(OLD.operation_entree_id) || ' WHERE id = ' || OLD.id);
END;

CREATE TRIGGER annuler_operation_ins AFTER INSERT ON operation BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM operation WHERE id = ' || NEW.id);
END;

CREATE TRIGGER annuler_operation_del AFTER DELETE ON operation BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO operation (id, compte_id, date, date_valeur, tiers_id, montant, devise_origine, montant_origine, taux_micro, moyen_paiement, numero, memo, categorie_id, etat, rapprochement_id, virement_id, echeance_id, import_id, id_bancaire, libelle_bancaire) VALUES (' || quote(OLD.id) || ',' || quote(OLD.compte_id) || ',' || quote(OLD.date) || ',' || quote(OLD.date_valeur) || ',' || quote(OLD.tiers_id) || ',' || quote(OLD.montant) || ',' || quote(OLD.devise_origine) || ',' || quote(OLD.montant_origine) || ',' || quote(OLD.taux_micro) || ',' || quote(OLD.moyen_paiement) || ',' || quote(OLD.numero) || ',' || quote(OLD.memo) || ',' || quote(OLD.categorie_id) || ',' || quote(OLD.etat) || ',' || quote(OLD.rapprochement_id) || ',' || quote(OLD.virement_id) || ',' || quote(OLD.echeance_id) || ',' || quote(OLD.import_id) || ',' || quote(OLD.id_bancaire) || ',' || quote(OLD.libelle_bancaire) || ')');
END;

CREATE TRIGGER annuler_operation_upd AFTER UPDATE ON operation BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE operation SET ' || 'id = ' || quote(OLD.id) || ', compte_id = ' || quote(OLD.compte_id) || ', date = ' || quote(OLD.date) || ', date_valeur = ' || quote(OLD.date_valeur) || ', tiers_id = ' || quote(OLD.tiers_id) || ', montant = ' || quote(OLD.montant) || ', devise_origine = ' || quote(OLD.devise_origine) || ', montant_origine = ' || quote(OLD.montant_origine) || ', taux_micro = ' || quote(OLD.taux_micro) || ', moyen_paiement = ' || quote(OLD.moyen_paiement) || ', numero = ' || quote(OLD.numero) || ', memo = ' || quote(OLD.memo) || ', categorie_id = ' || quote(OLD.categorie_id) || ', etat = ' || quote(OLD.etat) || ', rapprochement_id = ' || quote(OLD.rapprochement_id) || ', virement_id = ' || quote(OLD.virement_id) || ', echeance_id = ' || quote(OLD.echeance_id) || ', import_id = ' || quote(OLD.import_id) || ', id_bancaire = ' || quote(OLD.id_bancaire) || ', libelle_bancaire = ' || quote(OLD.libelle_bancaire) || ' WHERE id = ' || OLD.id);
END;

CREATE TRIGGER annuler_ligne_ventilation_ins AFTER INSERT ON ligne_ventilation BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM ligne_ventilation WHERE id = ' || NEW.id);
END;

CREATE TRIGGER annuler_ligne_ventilation_del AFTER DELETE ON ligne_ventilation BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO ligne_ventilation (id, operation_id, categorie_id, montant, memo, article) VALUES (' || quote(OLD.id) || ',' || quote(OLD.operation_id) || ',' || quote(OLD.categorie_id) || ',' || quote(OLD.montant) || ',' || quote(OLD.memo) || ',' || quote(OLD.article) || ')');
END;

CREATE TRIGGER annuler_ligne_ventilation_upd AFTER UPDATE ON ligne_ventilation BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE ligne_ventilation SET ' || 'id = ' || quote(OLD.id) || ', operation_id = ' || quote(OLD.operation_id) || ', categorie_id = ' || quote(OLD.categorie_id) || ', montant = ' || quote(OLD.montant) || ', memo = ' || quote(OLD.memo) || ', article = ' || quote(OLD.article) || ' WHERE id = ' || OLD.id);
END;

CREATE TRIGGER annuler_piece_jointe_ins AFTER INSERT ON piece_jointe BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM piece_jointe WHERE id = ' || NEW.id);
END;

CREATE TRIGGER annuler_piece_jointe_del AFTER DELETE ON piece_jointe BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO piece_jointe (id, operation_id, nom, type_mime, contenu, empreinte, donnees_ia_brutes) VALUES (' || quote(OLD.id) || ',' || quote(OLD.operation_id) || ',' || quote(OLD.nom) || ',' || quote(OLD.type_mime) || ',' || quote(OLD.contenu) || ',' || quote(OLD.empreinte) || ',' || quote(OLD.donnees_ia_brutes) || ')');
END;

CREATE TRIGGER annuler_piece_jointe_upd AFTER UPDATE ON piece_jointe BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE piece_jointe SET ' || 'id = ' || quote(OLD.id) || ', operation_id = ' || quote(OLD.operation_id) || ', nom = ' || quote(OLD.nom) || ', type_mime = ' || quote(OLD.type_mime) || ', contenu = ' || quote(OLD.contenu) || ', empreinte = ' || quote(OLD.empreinte) || ', donnees_ia_brutes = ' || quote(OLD.donnees_ia_brutes) || ' WHERE id = ' || OLD.id);
END;

CREATE TRIGGER annuler_echeance_ins AFTER INSERT ON echeance BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM echeance WHERE id = ' || NEW.id);
END;

CREATE TRIGGER annuler_echeance_del AFTER DELETE ON echeance BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO echeance (id, compte_id, compte_destination, tiers_id, categorie_id, montant, memo, periode, intervalle, jour, date_debut, date_fin, nb_occurrences, mode, report_jour_ouvre, prochaine_date) VALUES (' || quote(OLD.id) || ',' || quote(OLD.compte_id) || ',' || quote(OLD.compte_destination) || ',' || quote(OLD.tiers_id) || ',' || quote(OLD.categorie_id) || ',' || quote(OLD.montant) || ',' || quote(OLD.memo) || ',' || quote(OLD.periode) || ',' || quote(OLD.intervalle) || ',' || quote(OLD.jour) || ',' || quote(OLD.date_debut) || ',' || quote(OLD.date_fin) || ',' || quote(OLD.nb_occurrences) || ',' || quote(OLD.mode) || ',' || quote(OLD.report_jour_ouvre) || ',' || quote(OLD.prochaine_date) || ')');
END;

CREATE TRIGGER annuler_echeance_upd AFTER UPDATE ON echeance BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE echeance SET ' || 'id = ' || quote(OLD.id) || ', compte_id = ' || quote(OLD.compte_id) || ', compte_destination = ' || quote(OLD.compte_destination) || ', tiers_id = ' || quote(OLD.tiers_id) || ', categorie_id = ' || quote(OLD.categorie_id) || ', montant = ' || quote(OLD.montant) || ', memo = ' || quote(OLD.memo) || ', periode = ' || quote(OLD.periode) || ', intervalle = ' || quote(OLD.intervalle) || ', jour = ' || quote(OLD.jour) || ', date_debut = ' || quote(OLD.date_debut) || ', date_fin = ' || quote(OLD.date_fin) || ', nb_occurrences = ' || quote(OLD.nb_occurrences) || ', mode = ' || quote(OLD.mode) || ', report_jour_ouvre = ' || quote(OLD.report_jour_ouvre) || ', prochaine_date = ' || quote(OLD.prochaine_date) || ' WHERE id = ' || OLD.id);
END;
