//! Lecture d'une entrée de fuzzing comme une suite de petites décisions, et générateur
//! pseudo-aléatoire à graine fixe.

/// Lecteur d'une entrée : ne refuse jamais, rend des zéros une fois l'entrée épuisée.
///
/// Une cible construite sur ce lecteur doit s'arrêter à [`Lecture::fini`] ou borner ses tours.
#[derive(Debug, Clone)]
pub struct Lecture<'a>(&'a [u8]);

impl<'a> Lecture<'a> {
    /// Lecteur de `data`.
    pub fn new(data: &'a [u8]) -> Lecture<'a> {
        Lecture(data)
    }

    /// Vrai si tout a été lu.
    pub fn fini(&self) -> bool {
        self.0.is_empty()
    }

    /// Ce qui n'a pas été lu.
    pub fn reste(&self) -> &'a [u8] {
        self.0
    }

    /// Octet suivant.
    pub fn u8(&mut self) -> u8 {
        self.tableau::<1>()[0]
    }

    /// Entier de 16 bits gros-boutiste.
    pub fn u16(&mut self) -> u16 {
        u16::from_be_bytes(self.tableau())
    }

    /// Entier de 32 bits gros-boutiste.
    pub fn u32(&mut self) -> u32 {
        u32::from_be_bytes(self.tableau())
    }

    /// Entier de 64 bits gros-boutiste.
    pub fn u64(&mut self) -> u64 {
        u64::from_be_bytes(self.tableau())
    }

    /// Entier de `0..n` tiré d'un octet (`n` ≤ 256) ou de deux ; 0 si `n` est nul.
    pub fn parmi(&mut self, n: usize) -> usize {
        match n {
            0 => 0,
            1..=256 => usize::from(self.u8()) % n,
            _ => usize::from(self.u16()) % n,
        }
    }

    /// Bit de poids faible de l'octet suivant.
    pub fn oui(&mut self) -> bool {
        self.u8() & 1 == 1
    }

    /// Au plus `n` octets, moins s'il n'en reste pas assez.
    pub fn octets(&mut self, n: usize) -> &'a [u8] {
        let (a, b) = self.0.split_at(n.min(self.0.len()));
        self.0 = b;
        a
    }

    /// Exactement `N` octets, complétés par des zéros.
    pub fn tableau<const N: usize>(&mut self) -> [u8; N] {
        let lus = self.octets(N);
        let mut t = [0u8; N];
        t[..lus.len()].copy_from_slice(lus);
        t
    }

    /// Applique à `cible` jusqu'à `max` altérations (position sur 16 bits, masque) ; rend le
    /// nombre d'octets réellement changés.
    pub fn altere(&mut self, cible: &mut [u8], max: usize) -> usize {
        let avant = cible.to_vec();
        if cible.is_empty() {
            return 0;
        }
        for _ in 0..self.parmi(max + 1) {
            let i = usize::from(self.u16()) % cible.len();
            cible[i] ^= self.u8();
        }
        avant
            .iter()
            .zip(cible.iter())
            .filter(|(a, b)| a != b)
            .count()
    }
}

/// SplitMix64 : suite reproductible, sans dépendance ni prétention cryptographique.
#[derive(Debug, Clone)]
pub struct Alea(u64);

impl Alea {
    /// Générateur de graine `graine`.
    pub fn new(graine: u64) -> Alea {
        Alea(graine)
    }

    /// 64 bits suivants.
    pub fn u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Entier de `0..n` (0 si `n` est nul).
    pub fn sous(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.u64() % n as u64) as usize
        }
    }

    /// `n` octets.
    pub fn octets(&mut self, n: usize) -> Vec<u8> {
        (0..n.div_ceil(8))
            .flat_map(|_| self.u64().to_le_bytes())
            .take(n)
            .collect()
    }
}
