// Fabrique `exemple.mny`, un faux fichier Microsoft Money utilisé par les tests de pointo-money.
//
// Toutes les données sont inventées. Le fichier est une base Jet 4 écrite par Jackcess, avec les
// tables et colonnes de Money utiles à Pointo, puis transformée en base MSISAM : nom du moteur,
// sel, octets de contrôle du mot de passe et chiffrement RC4 des pages 1 à 14, comme Money.
//
// Pour le régénérer (Java 11 ou plus) :
//   javac -cp 'jars/*' GenererMoney.java
//   java -cp 'jars/*:.' GenererMoney exemple.mny [mot de passe]
// avec dans `jars/` : jackcess 4.0.x, commons-lang3 et commons-logging.

import com.healthmarketscience.jackcess.*;
import java.io.File;
import java.io.RandomAccessFile;
import java.math.BigDecimal;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.time.LocalDateTime;

public class GenererMoney {
  static final int PAGE = 4096;

  static Table table(Database db, String nom, Object[][] colonnes) throws Exception {
    TableBuilder tb = new TableBuilder(nom);
    for (Object[] c : colonnes) {
      tb.addColumn(new ColumnBuilder((String) c[0], (DataType) c[1]));
    }
    return tb.toTable(db);
  }

  static BigDecimal euros(long centimes) {
    return BigDecimal.valueOf(centimes, 2);
  }

  public static void main(String[] args) throws Exception {
    File f = new File(args[0]);
    String motDePasse = args.length > 1 ? args[1] : "";
    f.delete();
    Database db = new DatabaseBuilder(f).setFileFormat(Database.FileFormat.V2000).create();
    DataType L = DataType.LONG, T = DataType.TEXT, M = DataType.MONEY, D = DataType.SHORT_DATE_TIME,
        B = DataType.BOOLEAN, MEMO = DataType.MEMO, DBL = DataType.DOUBLE;

    Table crnc = table(db, "CRNC", new Object[][] {{"hcrnc", L}, {"szName", T}, {"szIsoCode", T}});
    crnc.addRow(1, "Euro", "EUR");
    crnc.addRow(2, "Dollar US", "USD");

    Table acct = table(db, "ACCT", new Object[][] {
        {"hacct", L}, {"at", L}, {"szFull", T}, {"amtOpen", M}, {"dtOpen", D}, {"fClosed", B},
        {"hcrnc", L}, {"hacctRel", L}, {"mComment", MEMO}, {"fFavorite", B}});
    acct.addRow(1, 0, "Compte courant test", euros(123456), LocalDateTime.of(2015, 1, 1, 0, 0), false, 1, null, "Compte d'essai", true);
    acct.addRow(2, 0, "Livret d'épargne test", euros(0), LocalDateTime.of(2016, 3, 1, 0, 0), false, 1, null, null, false);
    acct.addRow(3, 1, "Carte de crédit fermée", euros(-5000), LocalDateTime.of(2014, 6, 15, 0, 0), true, 1, null, null, false);
    acct.addRow(4, 0, "Compte en dollars", euros(10000), LocalDateTime.of(2018, 2, 1, 0, 0), false, 2, null, null, false);

    Table cat = table(db, "CAT", new Object[][] {
        {"hcat", L}, {"hct", L}, {"nLevel", L}, {"hcatParent", L}, {"szFull", T}, {"fHidden", B}});
    cat.addRow(130, 1, 0, null, "INCOME", false);
    cat.addRow(131, 2, 0, null, "EXPENSE", false);
    cat.addRow(140, 1, 1, 130, "Salaire", false);
    cat.addRow(150, 2, 1, 131, "Alimentation", false);
    cat.addRow(151, 2, 2, 150, "Courses", false);
    cat.addRow(152, 2, 2, 150, "Restaurant", false);
    cat.addRow(160, 2, 1, 131, "Logement", false);
    cat.addRow(161, 2, 2, 160, "Loyer", false);
    cat.addRow(170, 2, 1, 131, "Loisirs € et ♪", false);

    Table pay = table(db, "PAY", new Object[][] {
        {"hpay", L}, {"hpayParent", L}, {"szFull", T}, {"fHidden", B}});
    pay.addRow(1, null, "Supermarché Exemple", false);
    pay.addRow(2, null, "Bailleur Exemple", false);
    pay.addRow(3, null, "Employeur Exemple", false);
    pay.addRow(4, null, "Café du Coin", false);

    Table trn = table(db, "TRN", new Object[][] {
        {"htrn", L}, {"hacct", L}, {"hacctLink", L}, {"dt", D}, {"cs", L}, {"amt", M},
        {"szId", T}, {"hcat", L}, {"frq", L}, {"mMemo", MEMO}, {"grftt", L}, {"lHpay", L},
        {"cFrqInst", DBL}, {"hbillHead", L}, {"iinst", L}, {"dtSerial", D}});
    // 600 opérations ordinaires sur le compte courant, pour remplir plusieurs pages.
    int htrn = 1;
    for (int i = 0; i < 600; i++) {
      LocalDateTime dt = LocalDateTime.of(2020, 1, 1, 0, 0).plusDays(i);
      int cs = i < 400 ? 2 : (i < 550 ? 1 : 0);
      if (i % 30 == 0) {
        trn.addRow(htrn++, 1, null, dt, cs, euros(250000), null, 140, -1, "Paie " + i, 0, 3, null, null, -1, dt);
      } else if (i % 7 == 0) {
        trn.addRow(htrn++, 1, null, dt, cs, euros(-1250 - i), "10" + i, 152, -1, null, 0, 4, null, null, -1, dt);
      } else {
        trn.addRow(htrn++, 1, null, dt, cs, euros(-2000 - i * 3), null, 151, -1, null, 0, 1, null, null, -1, dt);
      }
    }
    // Opération ventilée (601) : parent sans catégorie, deux parts.
    trn.addRow(601, 1, null, LocalDateTime.of(2021, 9, 1, 0, 0), 0, euros(-10000), null, null, -1, "Ventilée", 0, 1, null, null, -1, null);
    trn.addRow(602, 1, null, LocalDateTime.of(2021, 9, 1, 0, 0), 0, euros(-7000), null, 151, -1, "part courses", 0, null, null, null, -1, null);
    trn.addRow(603, 1, null, LocalDateTime.of(2021, 9, 1, 0, 0), 0, euros(-3000), null, 152, -1, null, 0, null, null, null, -1, null);
    // Virement du compte courant vers le livret (604 → 605) : grftt 2 au départ, 2 + 4 à l'arrivée.
    trn.addRow(604, 1, 2, LocalDateTime.of(2021, 9, 2, 0, 0), 1, euros(-50000), null, null, -1, "Épargne", 2, null, null, null, -1, null);
    trn.addRow(605, 2, 1, LocalDateTime.of(2021, 9, 2, 0, 0), 1, euros(50000), null, null, -1, "Épargne", 6, null, null, null, -1, null);
    // Opération annulée (grftt 0x100) : à ignorer.
    trn.addRow(606, 1, null, LocalDateTime.of(2021, 9, 3, 0, 0), 0, euros(-999), null, 151, -1, null, 256, 1, null, null, -1, null);
    // Mémo long (stocké hors de la ligne).
    StringBuilder longMemo = new StringBuilder();
    for (int i = 0; i < 700; i++) longMemo.append("mémo long ").append(i).append(". ");
    trn.addRow(607, 3, null, LocalDateTime.of(2014, 7, 1, 0, 0), 2, euros(-4321), null, 170, -1, longMemo.toString(), 0, 4, null, null, -1, null);
    trn.addRow(608, 4, null, LocalDateTime.of(2018, 3, 1, 0, 0), 0, euros(-1999), null, 170, -1, null, 0, null, null, null, -1, null);
    // Modèle d'échéance : loyer mensuel (frq 3, tous les 1 mois), prochaine le 5 janvier 2026.
    trn.addRow(609, 1, null, LocalDateTime.of(2026, 1, 5, 0, 0), 0, euros(-85000), null, 161, 3, "Loyer", 0, 2, 1.0, 1, 0, null);

    Table split = table(db, "TRN_SPLIT", new Object[][] {{"htrn", L}, {"htrnParent", L}, {"iSplit", L}});
    split.addRow(602, 601, 0);
    split.addRow(603, 601, 1);

    Table xfer = table(db, "TRN_XFER", new Object[][] {{"htrnFrom", L}, {"htrnLink", L}});
    xfer.addRow(604, 605);

    Table bill = table(db, "BILL", new Object[][] {
        {"hbill", L}, {"st", L}, {"frq", L}, {"cFrqInst", DBL}, {"dt", D}, {"lHtrn", L}, {"iinst", L}});
    bill.addRow(1, 1, 3, 1.0, LocalDateTime.of(2026, 1, 5, 0, 0), 609, 0);

    // Lignes supprimées : ne doivent pas ressortir.
    Table fantomes = table(db, "TRN_FANTOME", new Object[][] {{"x", L}});
    fantomes.addRow(1);
    {
      Cursor c = CursorBuilder.createCursor(trn);
      while (c.moveToNextRow()) {
        Object id = c.getCurrentRowValue(trn.getColumn("htrn"));
        if (((Integer) id) >= 590 && ((Integer) id) < 600) c.deleteCurrentRow();
      }
    }
    // Une ligne agrandie après coup, pour obtenir une ligne déplacée (pointeur de débordement).
    {
      Cursor c = CursorBuilder.createCursor(trn);
      while (c.moveToNextRow()) {
        Object id = c.getCurrentRowValue(trn.getColumn("htrn"));
        if (((Integer) id) == 10) {
          c.setCurrentRowValue(trn.getColumn("mMemo"), "agrandi " + "x".repeat(300));
        }
      }
    }
    db.close();
    enMsisam(f, motDePasse);
  }

  static byte[] rc4(byte[] cle, byte[] donnees) {
    int[] s = new int[256];
    for (int i = 0; i < 256; i++) s[i] = i;
    for (int i = 0, j = 0; i < 256; i++) {
      j = (j + s[i] + (cle[i % cle.length] & 0xff)) & 0xff;
      int t = s[i]; s[i] = s[j]; s[j] = t;
    }
    byte[] sortie = new byte[donnees.length];
    for (int k = 0, i = 0, j = 0; k < donnees.length; k++) {
      i = (i + 1) & 0xff;
      j = (j + s[i]) & 0xff;
      int t = s[i]; s[i] = s[j]; s[j] = t;
      sortie[k] = (byte) (donnees[k] ^ s[(s[i] + s[j]) & 0xff]);
    }
    return sortie;
  }

  static void enMsisam(File f, String motDePasse) throws Exception {
    try (RandomAccessFile raf = new RandomAccessFile(f, "rw")) {
      byte[] p0 = new byte[PAGE];
      raf.seek(0);
      raf.readFully(p0);
      // Nom du moteur, même longueur que « Standard Jet DB ».
      byte[] nom = "MSISAM Database".getBytes(StandardCharsets.US_ASCII);
      System.arraycopy(nom, 0, p0, 4, nom.length);
      // L'en-tête 0x18..0x98 est chiffré par RC4 avec une clé fixe.
      byte[] cleEntete = {(byte) 0xC7, (byte) 0xDA, 0x39, 0x6B};
      byte[] entete = new byte[128];
      System.arraycopy(p0, 0x18, entete, 0, 128);
      entete = rc4(cleEntete, entete);
      byte[] sel = {0x2A, 0x11, 0x5C, 0x07, 0x33, 0x44, 0x55, 0x66};
      System.arraycopy(sel, 0, entete, 0x72 - 0x18, 8);
      System.arraycopy(rc4(cleEntete, entete), 0, p0, 0x18, 128);
      // Drapeaux : chiffrement moderne (0x04), condensé MD5.
      p0[0x298] = 0x1d;
      byte[] mdp = new byte[40];
      byte[] u = motDePasse.toUpperCase().getBytes(StandardCharsets.UTF_16LE);
      System.arraycopy(u, 0, mdp, 0, Math.min(40, u.length));
      byte[] condense = MessageDigest.getInstance("MD5").digest(mdp);
      // Contrôle du mot de passe : les 4 premiers octets du sel, chiffrés avec condensé + sel.
      byte[] cleControle = new byte[24];
      System.arraycopy(condense, 0, cleControle, 0, 16);
      System.arraycopy(sel, 0, cleControle, 16, 8);
      byte[] controle = rc4(cleControle, new byte[] {sel[0], sel[1], sel[2], sel[3]});
      System.arraycopy(controle, 0, p0, 0x2e9 + (sel[0] & 0xff), 4);
      raf.seek(0);
      raf.write(p0);
      long pages = raf.length() / PAGE;
      for (int n = 1; n <= 14 && n < pages; n++) {
        byte[] p = new byte[PAGE];
        raf.seek((long) n * PAGE);
        raf.readFully(p);
        byte[] cle = new byte[20];
        System.arraycopy(condense, 0, cle, 0, 16);
        for (int i = 0; i < 4; i++) cle[16 + i] = (byte) (sel[i] ^ (n >>> (8 * i)));
        raf.seek((long) n * PAGE);
        raf.write(rc4(cle, p));
      }
    }
  }
}
