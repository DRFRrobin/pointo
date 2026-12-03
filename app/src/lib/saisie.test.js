// Tests de la saisie rapide (dates abrégées, raccourcis, calculs dans le montant).
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  interpreterDate, raccourciDate, decalerMois, calculerMontant, formaterCentimes, versFr, estCalcul,
} from "./saisie.js";

test("dates tapées en abrégé", () => {
  const ref = "2026-11-15";
  assert.equal(interpreterDate("27", ref), "2026-11-27");
  assert.equal(interpreterDate("3/12", ref), "2026-12-03");
  assert.equal(interpreterDate("03.01.27", ref), "2027-01-03");
  assert.equal(interpreterDate("29-02-2028", ref), "2028-02-29");
  assert.equal(interpreterDate("2026-11-30", ref), "2026-11-30");
  assert.equal(interpreterDate("31/11", ref), null);
  assert.equal(interpreterDate("hier", ref), null);
  assert.equal(interpreterDate("", ref), null);
  assert.equal(versFr("2026-11-07"), "07/11/2026");
});

test("raccourcis de date comme dans Money", () => {
  const auj = "2026-12-01";
  assert.equal(raccourciDate("+", "2026-11-30", auj), "2026-12-01");
  assert.equal(raccourciDate("-", "2026-12-01", auj), "2026-11-30");
  assert.equal(raccourciDate("t", "2026-01-01", auj), auj);
  assert.equal(raccourciDate("PageUp", "2026-01-31", auj), "2026-02-28");
  assert.equal(raccourciDate("x", "2026-01-31", auj), null);
  assert.equal(decalerMois("2026-03-31", -1), "2026-02-28");
});

test("calculs dans le montant, au centime près", () => {
  assert.equal(calculerMontant("12,50+3,20"), 1570);
  assert.equal(calculerMontant("3*4,99"), 1497);
  assert.equal(calculerMontant("(100-12,5)/2"), 4375);
  assert.equal(calculerMontant("10/3"), 333);
  assert.equal(calculerMontant("1 234,56 €"), 123456);
  assert.equal(calculerMontant("-8,90"), -890);
  assert.equal(calculerMontant("42"), 4200);
  assert.equal(calculerMontant("12,"), 1200);
  assert.equal(calculerMontant("5/0"), null);
  assert.equal(calculerMontant("12++"), null);
  assert.equal(calculerMontant("abc"), null);
  assert.equal(formaterCentimes(1570), "15,70");
  assert.equal(formaterCentimes(-5), "-0,05");
  assert.ok(estCalcul("12,50+3"));
  assert.ok(!estCalcul("-12,50"));
});

test("calcul négatif arrondi comme le positif (demi-centime loin de zéro)", () => {
  assert.equal(calculerMontant("0,05/2"), 3);
  assert.equal(calculerMontant("-0,05/2"), -3);
  assert.equal(calculerMontant("-(0,05/2)"), -3);
  assert.equal(calculerMontant("-0,25*0,5"), -13);
  assert.equal(calculerMontant("0,25*0,5"), 13);
});
