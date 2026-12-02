-- Prêts amortissables (étape 3, tâche 3.9) : paramètres du tableau d'amortissement, un par
-- compte de prêt. `capital` en centimes, `taux_pb` en points de base (3 % = 300).
-- `assurance_mode` : 'aucune', 'taux' (points de base par an sur le capital emprunté) ou
-- 'mensuelle' (centimes par mois) ; `assurance_valeur` selon le mode.
-- `generees` : nombre d'échéances déjà inscrites sur les comptes (0 au départ).
CREATE TABLE pret (
    compte_id         INTEGER PRIMARY KEY REFERENCES compte(id) ON DELETE CASCADE,
    capital           INTEGER NOT NULL CHECK (capital > 0),
    taux_pb           INTEGER NOT NULL CHECK (taux_pb >= 0),
    duree_mois        INTEGER NOT NULL CHECK (duree_mois > 0),
    assurance_mode    TEXT    NOT NULL DEFAULT 'aucune',
    assurance_valeur  INTEGER NOT NULL DEFAULT 0,
    premiere_echeance TEXT    NOT NULL,
    generees          INTEGER NOT NULL DEFAULT 0
);

-- Définir, modifier ou retirer un prêt s'annule comme le reste (Ctrl+Z).
CREATE TRIGGER annuler_pret_ins AFTER INSERT ON pret BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM pret WHERE compte_id = ' || NEW.compte_id);
END;

CREATE TRIGGER annuler_pret_del AFTER DELETE ON pret BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO pret (compte_id, capital, taux_pb, duree_mois, assurance_mode, assurance_valeur, premiere_echeance, generees) VALUES (' || quote(OLD.compte_id) || ',' || quote(OLD.capital) || ',' || quote(OLD.taux_pb) || ',' || quote(OLD.duree_mois) || ',' || quote(OLD.assurance_mode) || ',' || quote(OLD.assurance_valeur) || ',' || quote(OLD.premiere_echeance) || ',' || quote(OLD.generees) || ')');
END;

CREATE TRIGGER annuler_pret_upd AFTER UPDATE ON pret BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE pret SET capital = ' || quote(OLD.capital) || ', taux_pb = ' || quote(OLD.taux_pb) || ', duree_mois = ' || quote(OLD.duree_mois) || ', assurance_mode = ' || quote(OLD.assurance_mode) || ', assurance_valeur = ' || quote(OLD.assurance_valeur) || ', premiere_echeance = ' || quote(OLD.premiere_echeance) || ', generees = ' || quote(OLD.generees) || ' WHERE compte_id = ' || OLD.compte_id);
END;
