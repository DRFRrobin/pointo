-- Budgets mensuels par catégorie de dépense (étape 3, F-69 à F-71). `montant` : centimes
-- positifs par mois, dans la devise `devise` (seuls les comptes de cette devise sont suivis).
CREATE TABLE budget (
    id           INTEGER PRIMARY KEY,
    categorie_id INTEGER NOT NULL REFERENCES categorie(id) ON DELETE CASCADE,
    devise       TEXT    NOT NULL,
    montant      INTEGER NOT NULL CHECK (montant > 0),
    UNIQUE (categorie_id, devise)
);

-- Définir, modifier ou retirer un budget s'annule comme le reste (Ctrl+Z).
CREATE TRIGGER annuler_budget_ins AFTER INSERT ON budget BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'DELETE FROM budget WHERE id = ' || NEW.id);
END;

CREATE TRIGGER annuler_budget_del AFTER DELETE ON budget BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO budget (id, categorie_id, devise, montant) VALUES (' || quote(OLD.id) || ',' || quote(OLD.categorie_id) || ',' || quote(OLD.devise) || ',' || quote(OLD.montant) || ')');
END;

CREATE TRIGGER annuler_budget_upd AFTER UPDATE ON budget BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE budget SET ' || 'id = ' || quote(OLD.id) || ', categorie_id = ' || quote(OLD.categorie_id) || ', devise = ' || quote(OLD.devise) || ', montant = ' || quote(OLD.montant) || ' WHERE id = ' || OLD.id);
END;
