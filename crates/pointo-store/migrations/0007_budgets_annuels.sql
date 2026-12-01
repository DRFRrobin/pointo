-- Budgets annuels et report d'un mois sur l'autre (étape 3, tâche 3.4, F-72).
-- `periode` : 'mensuel' (montant par mois) ou 'annuel' (montant pour l'année civile).
-- `report` : 1 pour reporter le reste (ou le dépassement) d'un mois sur le suivant.
ALTER TABLE budget ADD COLUMN periode TEXT NOT NULL DEFAULT 'mensuel' CHECK (periode IN ('mensuel', 'annuel'));
ALTER TABLE budget ADD COLUMN report INTEGER NOT NULL DEFAULT 0 CHECK (report IN (0, 1));

-- Les déclencheurs d'annulation reprennent les nouvelles colonnes.
DROP TRIGGER annuler_budget_del;
DROP TRIGGER annuler_budget_upd;

CREATE TRIGGER annuler_budget_del AFTER DELETE ON budget BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'INSERT INTO budget (id, categorie_id, devise, montant, periode, report) VALUES (' || quote(OLD.id) || ',' || quote(OLD.categorie_id) || ',' || quote(OLD.devise) || ',' || quote(OLD.montant) || ',' || quote(OLD.periode) || ',' || quote(OLD.report) || ')');
END;

CREATE TRIGGER annuler_budget_upd AFTER UPDATE ON budget BEGIN
  INSERT INTO annuler_journal (pile, lot, sql) VALUES ((SELECT valeur FROM parametre WHERE cle='_pile'), (SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='_lot'), 'UPDATE budget SET ' || 'id = ' || quote(OLD.id) || ', categorie_id = ' || quote(OLD.categorie_id) || ', devise = ' || quote(OLD.devise) || ', montant = ' || quote(OLD.montant) || ', periode = ' || quote(OLD.periode) || ', report = ' || quote(OLD.report) || ' WHERE id = ' || OLD.id);
END;
