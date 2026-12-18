//! Écriture d'une archive ZIP sans compression (méthode « stored »), sans bibliothèque :
//! suffisant pour l'export complet et les classeurs XLSX, que tout logiciel sait relire.
//! Au-delà de 4 Gio ou de 65 535 fichiers, l'archive passe au format ZIP64 (lu par
//! l'Explorateur Windows, 7-Zip, macOS…) au lieu de produire des tailles fausses.

/// Table du CRC-32 (polynôme 0xEDB88320), calculée à la compilation : un octet par tour au
/// lieu d'un bit, soit environ 8 fois plus rapide sur des gigaoctets de justificatifs.
const TABLE_CRC: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u32;
        let mut k = 0;
        while k < 8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
            k += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

fn crc32(octets: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in octets {
        crc = (crc >> 8) ^ TABLE_CRC[((crc ^ u32::from(b)) & 0xFF) as usize];
    }
    !crc
}

/// Valeur qui, dans un champ 32 bits, renvoie au champ ZIP64.
const PLEIN32: u32 = u32::MAX;
const PLEIN16: u16 = u16::MAX;

/// Archive en construction : `ajouter` puis `terminer`.
#[derive(Default)]
pub struct Zip {
    donnees: Vec<u8>,
    central: Vec<u8>,
    nombre: u64,
    zip64: bool,
}

fn u16le(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn u32le(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn u64le(v: &mut Vec<u8>, x: u64) {
    v.extend_from_slice(&x.to_le_bytes());
}

impl Zip {
    pub fn nouveau() -> Self {
        Self::default()
    }

    /// Ajoute un fichier ; `nom` utilise des `/` (« pieces/12-ticket.jpg »), encodé en UTF-8.
    pub fn ajouter(&mut self, nom: &str, contenu: &[u8]) {
        let crc = crc32(contenu);
        let taille = contenu.len() as u64;
        let decalage = self.donnees.len() as u64;
        // Un nom de plus de 65 535 octets n'existe pas ici (noms construits par Pointo) :
        // coupé à une limite de caractère plutôt qu'au milieu d'un caractère UTF-8.
        let mut fin = nom.len().min(usize::from(PLEIN16));
        while !nom.is_char_boundary(fin) {
            fin -= 1;
        }
        let nom_octets = &nom.as_bytes()[..fin];
        let longueur_nom = fin as u16;
        let grand = taille >= u64::from(PLEIN32) || decalage >= u64::from(PLEIN32);
        self.zip64 |= grand;
        let version: u16 = if grand { 45 } else { 20 };
        let t32 = if grand { PLEIN32 } else { taille as u32 };
        // En-tête local.
        let d = &mut self.donnees;
        u32le(d, 0x0403_4b50);
        u16le(d, version); // version nécessaire
        u16le(d, 0x0800); // drapeau : noms en UTF-8
        u16le(d, 0); // stocké
        u16le(d, 0); // heure
        u16le(d, 0x21); // date : 1980-01-01
        u32le(d, crc);
        u32le(d, t32);
        u32le(d, t32);
        u16le(d, longueur_nom);
        u16le(d, if grand { 20 } else { 0 });
        d.extend_from_slice(nom_octets);
        if grand {
            u16le(d, 0x0001);
            u16le(d, 16);
            u64le(d, taille);
            u64le(d, taille);
        }
        d.extend_from_slice(contenu);
        // Entrée du répertoire central.
        let c = &mut self.central;
        u32le(c, 0x0201_4b50);
        u16le(c, version);
        u16le(c, version);
        u16le(c, 0x0800);
        u16le(c, 0);
        u16le(c, 0);
        u16le(c, 0x21);
        u32le(c, crc);
        u32le(c, t32);
        u32le(c, t32);
        u16le(c, longueur_nom);
        u16le(c, if grand { 28 } else { 0 });
        u16le(c, 0);
        u16le(c, 0);
        u16le(c, 0);
        u32le(c, 0);
        u32le(c, if grand { PLEIN32 } else { decalage as u32 });
        c.extend_from_slice(nom_octets);
        if grand {
            u16le(c, 0x0001);
            u16le(c, 24);
            u64le(c, taille);
            u64le(c, taille);
            u64le(c, decalage);
        }
        self.nombre += 1;
    }

    pub fn terminer(mut self) -> Vec<u8> {
        let debut_central = self.donnees.len() as u64;
        let taille_central = self.central.len() as u64;
        let zip64 = self.zip64
            || self.nombre >= u64::from(PLEIN16)
            || debut_central >= u64::from(PLEIN32)
            || taille_central >= u64::from(PLEIN32);
        self.donnees.extend_from_slice(&self.central);
        let d = &mut self.donnees;
        if zip64 {
            let debut_fin64 = d.len() as u64;
            // Fin de répertoire ZIP64, puis son localisateur.
            u32le(d, 0x0606_4b50);
            u64le(d, 44);
            u16le(d, 45);
            u16le(d, 45);
            u32le(d, 0);
            u32le(d, 0);
            u64le(d, self.nombre);
            u64le(d, self.nombre);
            u64le(d, taille_central);
            u64le(d, debut_central);
            u32le(d, 0x0706_4b50);
            u32le(d, 0);
            u64le(d, debut_fin64);
            u32le(d, 1);
        }
        let n16 = if zip64 { PLEIN16 } else { self.nombre as u16 };
        u32le(d, 0x0605_4b50);
        u16le(d, 0);
        u16le(d, 0);
        u16le(d, n16);
        u16le(d, n16);
        u32le(
            d,
            if zip64 {
                PLEIN32
            } else {
                taille_central as u32
            },
        );
        u32le(d, if zip64 { PLEIN32 } else { debut_central as u32 });
        u16le(d, 0);
        self.donnees
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_connu() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn archive_relisible_par_un_lecteur_zip() {
        let mut z = Zip::nouveau();
        z.ajouter("a.txt", b"bonjour");
        z.ajouter("pieces/\u{e9}t\u{e9}.bin", &[0, 1, 2]);
        let octets = z.terminer();
        let mut archive = calamine_zip(&octets);
        assert_eq!(archive.len(), 2);
        assert_eq!(archive.remove(0), ("a.txt".to_owned(), b"bonjour".to_vec()));
    }

    #[test]
    fn plus_de_65535_fichiers_en_zip64() {
        let mut z = Zip::nouveau();
        for i in 0..70_000u32 {
            z.ajouter(&format!("p/{i}"), &[1]);
        }
        let octets = z.terminer();
        // Fin classique qui renvoie au ZIP64, et le vrai nombre dans la fin ZIP64.
        let fin = octets.len() - 22;
        assert_eq!(&octets[fin..fin + 4], &[0x50, 0x4b, 5, 6]);
        assert_eq!(
            u16::from_le_bytes([octets[fin + 10], octets[fin + 11]]),
            u16::MAX
        );
        let fin64 = fin - 20 - 56;
        assert_eq!(&octets[fin64..fin64 + 4], &[0x50, 0x4b, 6, 6]);
        let nombre = u64::from_le_bytes(octets[fin64 + 32..fin64 + 40].try_into().unwrap());
        assert_eq!(nombre, 70_000);
        assert_eq!(calamine_zip(&octets).len(), 70_000);
    }

    /// Relecture minimale (en-têtes locaux) pour le test.
    fn calamine_zip(octets: &[u8]) -> Vec<(String, Vec<u8>)> {
        let mut i = 0;
        let mut sortie = Vec::new();
        while octets[i..].starts_with(&[0x50, 0x4b, 3, 4]) {
            let lire16 = |p: usize| usize::from(u16::from_le_bytes([octets[p], octets[p + 1]]));
            let taille = u32::from_le_bytes(octets[i + 18..i + 22].try_into().unwrap()) as usize;
            let n = lire16(i + 26);
            let nom = String::from_utf8(octets[i + 30..i + 30 + n].to_vec()).unwrap();
            let debut = i + 30 + n;
            sortie.push((nom, octets[debut..debut + taille].to_vec()));
            i = debut + taille;
        }
        sortie
    }
}
