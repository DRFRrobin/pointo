//! Écriture d'une archive ZIP sans compression (méthode « stored »), sans bibliothèque :
//! suffisant pour l'export complet et les classeurs XLSX, que tout logiciel sait relire.

fn crc32(octets: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in octets {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let masque = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & masque);
        }
    }
    !crc
}

/// Archive en construction : `ajouter` puis `terminer`.
#[derive(Default)]
pub struct Zip {
    donnees: Vec<u8>,
    central: Vec<u8>,
    nombre: u16,
}

fn u16le(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn u32le(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}

impl Zip {
    pub fn nouveau() -> Self {
        Self::default()
    }

    /// Ajoute un fichier ; `nom` utilise des `/` (« pieces/12-ticket.jpg »), encodé en UTF-8.
    pub fn ajouter(&mut self, nom: &str, contenu: &[u8]) {
        let crc = crc32(contenu);
        let taille = u32::try_from(contenu.len()).unwrap_or(u32::MAX);
        let decalage = u32::try_from(self.donnees.len()).unwrap_or(u32::MAX);
        let nom_octets = nom.as_bytes();
        let longueur_nom = u16::try_from(nom_octets.len()).unwrap_or(u16::MAX);
        // En-tête local.
        let d = &mut self.donnees;
        u32le(d, 0x0403_4b50);
        u16le(d, 20); // version nécessaire
        u16le(d, 0x0800); // drapeau : noms en UTF-8
        u16le(d, 0); // stocké
        u16le(d, 0); // heure
        u16le(d, 0x21); // date : 1980-01-01
        u32le(d, crc);
        u32le(d, taille);
        u32le(d, taille);
        u16le(d, longueur_nom);
        u16le(d, 0);
        d.extend_from_slice(&nom_octets[..usize::from(longueur_nom)]);
        d.extend_from_slice(contenu);
        // Entrée du répertoire central.
        let c = &mut self.central;
        u32le(c, 0x0201_4b50);
        u16le(c, 20);
        u16le(c, 20);
        u16le(c, 0x0800);
        u16le(c, 0);
        u16le(c, 0);
        u16le(c, 0x21);
        u32le(c, crc);
        u32le(c, taille);
        u32le(c, taille);
        u16le(c, longueur_nom);
        u16le(c, 0);
        u16le(c, 0);
        u16le(c, 0);
        u16le(c, 0);
        u32le(c, 0);
        u32le(c, decalage);
        c.extend_from_slice(&nom_octets[..usize::from(longueur_nom)]);
        self.nombre = self.nombre.saturating_add(1);
    }

    pub fn terminer(mut self) -> Vec<u8> {
        let debut_central = u32::try_from(self.donnees.len()).unwrap_or(u32::MAX);
        let taille_central = u32::try_from(self.central.len()).unwrap_or(u32::MAX);
        self.donnees.extend_from_slice(&self.central);
        let d = &mut self.donnees;
        u32le(d, 0x0605_4b50);
        u16le(d, 0);
        u16le(d, 0);
        u16le(d, self.nombre);
        u16le(d, self.nombre);
        u32le(d, taille_central);
        u32le(d, debut_central);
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
