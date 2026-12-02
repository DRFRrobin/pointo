-- Ventilation avec virement (façon Money) : une ligne de ventilation peut envoyer sa part vers
-- un autre compte au lieu d'une catégorie. `compte_virement` est alors renseigné et
-- `categorie_id` vide ; `operation_liee` est l'opération créée en miroir sur l'autre compte.
-- Cette opération miroir porte `ventilation_source` (l'opération ventilée d'origine) : elle
-- compte comme un virement (ni dépense ni revenu) et se modifie depuis l'origine.

ALTER TABLE operation ADD COLUMN ventilation_source INTEGER REFERENCES operation(id);

DROP TRIGGER annuler_operation_del;
DROP TRIGGER annuler_operation_upd;

CREATE TRIGGER annuler_operation_del AFTER DELETE ON operation BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO operation (id, compte_id, date, date_valeur, tiers_id, montant, devise_origine, montant_origine, taux_micro, moyen_paiement, numero, memo, categorie_id, etat, rapprochement_id, virement_id, echeance_id, import_id, id_bancaire, libelle_bancaire, ventilation_source) VALUES (' || quote(OLD.id) || ',' || quote(OLD.compte_id) || ',' || quote(OLD.date) || ',' || quote(OLD.date_valeur) || ',' || quote(OLD.tiers_id) || ',' || quote(OLD.montant) || ',' || quote(OLD.devise_origine) || ',' || quote(OLD.montant_origine) || ',' || quote(OLD.taux_micro) || ',' || quote(OLD.moyen_paiement) || ',' || quote(OLD.numero) || ',' || quote(OLD.memo) || ',' || quote(OLD.categorie_id) || ',' || quote(OLD.etat) || ',' || quote(OLD.rapprochement_id) || ',' || quote(OLD.virement_id) || ',' || quote(OLD.echeance_id) || ',' || quote(OLD.import_id) || ',' || quote(OLD.id_bancaire) || ',' || quote(OLD.libelle_bancaire) || ',' || quote(OLD.ventilation_source) || ')');
END;

CREATE TRIGGER annuler_operation_upd AFTER UPDATE ON operation BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE operation SET ' || 'id = ' || quote(OLD.id) || ', compte_id = ' || quote(OLD.compte_id) || ', date = ' || quote(OLD.date) || ', date_valeur = ' || quote(OLD.date_valeur) || ', tiers_id = ' || quote(OLD.tiers_id) || ', montant = ' || quote(OLD.montant) || ', devise_origine = ' || quote(OLD.devise_origine) || ', montant_origine = ' || quote(OLD.montant_origine) || ', taux_micro = ' || quote(OLD.taux_micro) || ', moyen_paiement = ' || quote(OLD.moyen_paiement) || ', numero = ' || quote(OLD.numero) || ', memo = ' || quote(OLD.memo) || ', categorie_id = ' || quote(OLD.categorie_id) || ', etat = ' || quote(OLD.etat) || ', rapprochement_id = ' || quote(OLD.rapprochement_id) || ', virement_id = ' || quote(OLD.virement_id) || ', echeance_id = ' || quote(OLD.echeance_id) || ', import_id = ' || quote(OLD.import_id) || ', id_bancaire = ' || quote(OLD.id_bancaire) || ', libelle_bancaire = ' || quote(OLD.libelle_bancaire) || ', ventilation_source = ' || quote(OLD.ventilation_source) || ' WHERE id = ' || OLD.id);
END;

-- `categorie_id` devient facultatif : on recrée la table (SQLite ne sait pas retirer un
-- NOT NULL), données et identifiants gardés.
DROP TRIGGER annuler_ligne_ventilation_ins;
DROP TRIGGER annuler_ligne_ventilation_del;
DROP TRIGGER annuler_ligne_ventilation_upd;

CREATE TABLE ligne_ventilation_v2 (
    id              INTEGER PRIMARY KEY,
    operation_id    INTEGER NOT NULL REFERENCES operation(id) ON DELETE CASCADE,
    categorie_id    INTEGER REFERENCES categorie(id),
    montant         INTEGER NOT NULL,
    memo            TEXT    NOT NULL DEFAULT '',
    article         TEXT,
    compte_virement INTEGER REFERENCES compte(id),
    operation_liee  INTEGER REFERENCES operation(id),
    CHECK ((categorie_id IS NULL) <> (compte_virement IS NULL))
);
INSERT INTO ligne_ventilation_v2 (id, operation_id, categorie_id, montant, memo, article)
    SELECT id, operation_id, categorie_id, montant, memo, article FROM ligne_ventilation;
DROP TABLE ligne_ventilation;
ALTER TABLE ligne_ventilation_v2 RENAME TO ligne_ventilation;
CREATE INDEX idx_ligne_ventilation_operation ON ligne_ventilation(operation_id);

CREATE TRIGGER annuler_ligne_ventilation_ins AFTER INSERT ON ligne_ventilation BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM ligne_ventilation WHERE id = ' || NEW.id);
END;

CREATE TRIGGER annuler_ligne_ventilation_del AFTER DELETE ON ligne_ventilation BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO ligne_ventilation (id, operation_id, categorie_id, montant, memo, article, compte_virement, operation_liee) VALUES (' || quote(OLD.id) || ',' || quote(OLD.operation_id) || ',' || quote(OLD.categorie_id) || ',' || quote(OLD.montant) || ',' || quote(OLD.memo) || ',' || quote(OLD.article) || ',' || quote(OLD.compte_virement) || ',' || quote(OLD.operation_liee) || ')');
END;

CREATE TRIGGER annuler_ligne_ventilation_upd AFTER UPDATE ON ligne_ventilation BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE ligne_ventilation SET ' || 'id = ' || quote(OLD.id) || ', operation_id = ' || quote(OLD.operation_id) || ', categorie_id = ' || quote(OLD.categorie_id) || ', montant = ' || quote(OLD.montant) || ', memo = ' || quote(OLD.memo) || ', article = ' || quote(OLD.article) || ', compte_virement = ' || quote(OLD.compte_virement) || ', operation_liee = ' || quote(OLD.operation_liee) || ' WHERE id = ' || OLD.id);
END;
