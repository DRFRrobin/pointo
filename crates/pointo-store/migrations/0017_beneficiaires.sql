-- Bénéficiaires de virements : tiers externes (une personne, un organisme) proposés à côté des
-- comptes dans l'onglet « Virement » de la saisie.
ALTER TABLE tiers ADD COLUMN beneficiaire INTEGER NOT NULL DEFAULT 0 CHECK (beneficiaire IN (0, 1));

DROP TRIGGER IF EXISTS annuler_tiers_del;
DROP TRIGGER IF EXISTS annuler_tiers_upd;

CREATE TRIGGER annuler_tiers_del AFTER DELETE ON tiers BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO tiers (id, nom, categorie_par_defaut, beneficiaire) VALUES (' || quote(OLD.id) || ',' || quote(OLD.nom) || ',' || quote(OLD.categorie_par_defaut) || ',' || quote(OLD.beneficiaire) || ')');
END;

CREATE TRIGGER annuler_tiers_upd AFTER UPDATE ON tiers BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE tiers SET ' || 'id = ' || quote(OLD.id) || ', nom = ' || quote(OLD.nom) || ', categorie_par_defaut = ' || quote(OLD.categorie_par_defaut) || ', beneficiaire = ' || quote(OLD.beneficiaire) || ' WHERE id = ' || OLD.id);
END;
