//! Images MJPEG d'une webcam, partie PORTABLE : contrôle de l'en-tête avant tout décodage. Le décodage
//! lui-même est dans le module `mjpeg_linux`, seul endroit lié à une bibliothèque ; `v4l2` le reçoit de
//! son système ([`crate::v4l2::System::jpeg`]).
//!
//! Chaque image MJPEG est une image JPEG entière. N'est donnée au décodeur que celle qui est à coup sûr
//! du genre que livre une webcam : codage séquentiel de Huffman sur 8 bits, un seul balayage, taille
//! exacte du mode négocié, échantillonnage éprouvé par les essais. Une image qui annonce une autre
//! taille est donc refusée avant toute allocation : la mémoire est bornée par le mode négocié.
//!
//! Deux écarts courants à la norme sont admis :
//! * **tables de Huffman absentes** (segment DHT) : beaucoup de webcams UVC les omettent, ce sont alors
//!   celles de l'annexe K de la norme, que le décodeur connaît ;
//! * **marque de fin absente** : elle est ajoutée. Le décodeur refuse ensuite presque toute image à
//!   laquelle il manque des données.

use std::borrow::Cow;

/// Décode la luminance d'une image JPEG de la taille donnée (largeur, hauteur) dans un plan compact.
/// Jamais de panique ; après une erreur, le contenu du plan n'a pas de sens.
pub type ToLuma = fn(&[u8], u32, u32, &mut Vec<u8>) -> Result<(), String>;

/// Appel d'une bibliothèque de décodage : une image dont l'en-tête est contrôlé, largeur, hauteur, plan.
pub type Library = fn(&[u8], usize, usize, &mut Vec<u8>) -> Result<(), String>;

/// Contrôle l'image ([`check`]), puis la décode par `library`. Une panique de la bibliothèque devient une
/// erreur ordinaire. C'est un filet : aucune n'a été vue avec la version retenue, mais des versions
/// précédentes en ont eu sur des images abîmées.
pub fn decode_with(
    library: Library,
    data: &[u8],
    width: u32,
    height: u32,
    out: &mut Vec<u8>,
) -> Result<(), String> {
    let data = check(data, width, height)?;
    let call = || library(&data, width as usize, height as usize, out);
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(call))
        .unwrap_or_else(|_| Err("le décodeur MJPEG a échoué sur cette image".into()))
}

/// Facteurs d'échantillonnage admis (un octet par composante : horizontal, vertical), luminance en
/// tête et toujours à pleine résolution.
const SAMPLINGS: [&[u8]; 8] = [
    // Luminance seule : un facteur unique ne change rien à l'image.
    &[0x11],
    &[0x21],
    &[0x22],
    // 4:4:4, 4:2:2 (les deux écritures), 4:2:0, 4:1:1.
    &[0x11, 0x11, 0x11],
    &[0x21, 0x11, 0x11],
    &[0x22, 0x12, 0x12],
    &[0x22, 0x11, 0x11],
    &[0x41, 0x11, 0x11],
];

const EOI: [u8; 2] = [0xff, 0xd9];

/// Contrôle l'en-tête de `data`, image attendue en `width` × `height`. Rend les octets à décoder :
/// `data`, plus une marque de fin si elle manque.
pub fn check(data: &[u8], width: u32, height: u32) -> Result<Cow<'_, [u8]>, String> {
    const SHORT: &str = "image MJPEG tronquée dans son en-tête";
    if data.is_empty() {
        return Err("image MJPEG vide".into());
    }
    let mut rest = data
        .strip_prefix(&[0xff, 0xd8])
        .ok_or("ce n'est pas une image JPEG")?;
    let mut sampling: Option<Vec<u8>> = None;
    let sampling = loop {
        // Des octets 0xFF de remplissage sont admis avant une marque.
        let at = rest.iter().position(|b| *b != 0xff).ok_or(SHORT)?;
        let marker = rest[at];
        if at == 0 || matches!(marker, 0x00 | 0x01 | 0xd0..=0xd9) {
            return Err("en-tête MJPEG illisible".into());
        }
        rest = &rest[at + 1..];
        let length = match rest {
            [a, b, ..] => usize::from(u16::from_be_bytes([*a, *b])),
            _ => return Err(SHORT.into()),
        };
        let body = rest.get(2..length.max(2)).ok_or(SHORT)?;
        rest = &rest[2 + body.len()..];
        match marker {
            0xc0 | 0xc1 => {
                if sampling.is_some() {
                    return Err("image MJPEG à deux en-têtes de trame".into());
                }
                sampling = Some(frame(body, width, height)?);
            }
            // Progressif, sans perte, arithmétique, hiérarchique (0xC4 : tables, 0xC8 : réservée).
            0xc2 | 0xc3 | 0xc5..=0xc7 | 0xc9..=0xcf => {
                return Err(format!("codage JPEG non géré (marque {marker:#04x})"));
            }
            0xda => {
                let sampling = sampling.ok_or("image MJPEG sans en-tête de trame")?;
                if body.first().map(|b| usize::from(*b)) != Some(sampling.len()) {
                    return Err("image MJPEG en plusieurs balayages, non gérée".into());
                }
                break sampling;
            }
            _ => {}
        }
    };
    // Dans les données, 0xFF est toujours suivi d'un zéro ou d'une marque de reprise : la suite cherchée
    // ne peut être que la fin.
    if rest.windows(2).rev().any(|w| w == EOI) {
        return Ok(Cow::Borrowed(data));
    }
    // Des zéros suivent : remplissage du tampon, sauf ceux qui peuvent appartenir à l'image.
    let used = data.iter().rposition(|b| *b != 0).map_or(0, |k| k + 1);
    let used = (used + last_zeros(&sampling)).min(data.len());
    Ok(Cow::Owned([&data[..used], &EOI].concat()))
}

/// Octets nuls de fin gardés. Sans couleur, chacun des derniers blocs de chrominance s'écrit en quatre
/// bits nuls (tables de l'annexe K), et un octet 0xFF est toujours suivi d'un zéro.
///
/// Ce n'est pas un maximum : une image saine peut finir par deux octets nuls, rarement trois, hors de
/// l'écriture `2x2, 1x2, 1x2` du 4:2:2, quand le dernier bloc de luminance porte du détail jusqu'à son
/// dernier coefficient. Sans marque de fin, elle peut alors être refusée. Vu sur 133 petites images de
/// bruit pur sur 180 000, sur aucune des 240 000 images douces ou unies. En garder plus ferait passer pour
/// entières davantage d'images coupées dont la luminance est fausse.
///
/// Limite connue : une webcam qui enverrait ses propres tables de Huffman ET omettrait la marque de fin
/// perdrait des images unies, qui peuvent alors finir par bien plus de zéros.
fn last_zeros(sampling: &[u8]) -> usize {
    let blocks: u8 = sampling[1..].iter().map(|s| (s >> 4) * (s & 15)).sum();
    usize::from(blocks / 2).max(1)
}

/// Contrôle l'en-tête de trame (SOF) ; rend les facteurs d'échantillonnage.
fn frame(body: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    let [depth, h1, h0, w1, w0, n, rows @ ..] = body else {
        return Err("en-tête de trame MJPEG trop court".into());
    };
    if *depth != 8 {
        return Err(format!("image MJPEG sur {depth} bits, non gérée"));
    }
    let (w, h) = (
        u32::from(u16::from_be_bytes([*w1, *w0])),
        u32::from(u16::from_be_bytes([*h1, *h0])),
    );
    if (w, h) != (width, height) {
        return Err(format!(
            "image MJPEG de {w}x{h}, alors que le mode négocié est {width}x{height}"
        ));
    }
    let n = usize::from(*n);
    if rows.len() != 3 * n {
        return Err("en-tête de trame MJPEG incohérent".into());
    }
    let sampling: Vec<u8> = rows.chunks_exact(3).map(|c| c[1]).collect();
    if !SAMPLINGS.contains(&sampling.as_slice()) {
        return Err(format!(
            "échantillonnage MJPEG non géré ({n} composantes : {sampling:02x?})"
        ));
    }
    Ok(sampling)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    // --- Images fabriquées ---

    /// Codeur JPEG séquentiel écrit pour les essais : aucune image du dépôt ne vient d'ailleurs. Une
    /// table de quantification pour toutes les composantes, tables de Huffman de l'annexe K.
    pub(crate) struct Jpeg<'a> {
        pub w: usize,
        pub h: usize,
        pub luma: &'a [u8],
        /// Facteurs (horizontal, vertical) de chaque composante, luminance en tête.
        pub factors: &'a [(usize, usize)],
        /// Quantification : 0, aucune (pas de 1 partout) ; sinon la table de luminance de l'annexe K,
        /// en pour cent (100 : la table même).
        pub quant: usize,
        /// Tables de Huffman écrites dans l'image (segments DHT).
        pub tables: bool,
        /// Intervalle de reprise, en unités de codage (0 : aucun).
        pub restart: usize,
        /// Image sans couleur (chrominance à 128 partout).
        pub grey: bool,
    }

    /// Échantillonnages admis, dans l'ordre de [`SAMPLINGS`].
    pub(crate) const ACCEPTED: [&[(usize, usize)]; 8] = [
        &[(1, 1)],
        &[(2, 1)],
        &[(2, 2)],
        &[(1, 1), (1, 1), (1, 1)],
        S422,
        &[(2, 2), (1, 2), (1, 2)],
        &[(2, 2), (1, 1), (1, 1)],
        &[(4, 1), (1, 1), (1, 1)],
    ];
    const S422: &[(usize, usize)] = &[(2, 1), (1, 1), (1, 1)];

    /// Ordre de lecture des coefficients d'un bloc.
    const ZIGZAG: [usize; 64] = [
        0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27,
        20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51,
        58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
    ];

    /// Table K.1 (quantification de la luminance).
    const STEPS: [u32; 64] = [
        16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69,
        56, 14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81,
        104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
    ];

    /// Tables K.3 à K.6 : classe et rang, nombre de codes de chaque longueur, symboles.
    fn huffman() -> [(u8, [u8; 16], Vec<u8>); 4] {
        let hex = |s: &str| -> Vec<u8> {
            s.split_whitespace()
                .map(|b| u8::from_str_radix(b, 16).unwrap())
                .collect()
        };
        [
            (
                0x00,
                [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0],
                (0..12).collect(),
            ),
            (
                0x01,
                [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0],
                (0..12).collect(),
            ),
            (
                0x10,
                [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7d],
                hex(
                    "01 02 03 00 04 11 05 12 21 31 41 06 13 51 61 07 22 71 14 32 81 91 a1 08 23 42 \
                     b1 c1 15 52 d1 f0 24 33 62 72 82 09 0a 16 17 18 19 1a 25 26 27 28 29 2a 34 35 \
                     36 37 38 39 3a 43 44 45 46 47 48 49 4a 53 54 55 56 57 58 59 5a 63 64 65 66 67 \
                     68 69 6a 73 74 75 76 77 78 79 7a 83 84 85 86 87 88 89 8a 92 93 94 95 96 97 98 \
                     99 9a a2 a3 a4 a5 a6 a7 a8 a9 aa b2 b3 b4 b5 b6 b7 b8 b9 ba c2 c3 c4 c5 c6 c7 \
                     c8 c9 ca d2 d3 d4 d5 d6 d7 d8 d9 da e1 e2 e3 e4 e5 e6 e7 e8 e9 ea f1 f2 f3 f4 \
                     f5 f6 f7 f8 f9 fa",
                ),
            ),
            (
                0x11,
                [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 0x77],
                hex(
                    "00 01 02 03 11 04 05 21 31 06 12 41 51 07 61 71 13 22 32 81 08 14 42 91 a1 b1 \
                     c1 09 23 33 52 f0 15 62 72 d1 0a 16 24 34 e1 25 f1 17 18 19 1a 26 27 28 29 2a \
                     35 36 37 38 39 3a 43 44 45 46 47 48 49 4a 53 54 55 56 57 58 59 5a 63 64 65 66 \
                     67 68 69 6a 73 74 75 76 77 78 79 7a 82 83 84 85 86 87 88 89 8a 92 93 94 95 96 \
                     97 98 99 9a a2 a3 a4 a5 a6 a7 a8 a9 aa b2 b3 b4 b5 b6 b7 b8 b9 ba c2 c3 c4 c5 \
                     c6 c7 c8 c9 ca d2 d3 d4 d5 d6 d7 d8 d9 da e2 e3 e4 e5 e6 e7 e8 e9 ea f2 f3 f4 \
                     f5 f6 f7 f8 f9 fa",
                ),
            ),
        ]
    }

    /// Image en cours d'écriture, bit par bit.
    struct Bits {
        out: Vec<u8>,
        part: u8,
        filled: u32,
    }

    impl Bits {
        fn put(&mut self, value: u32, length: u32) {
            for k in (0..length).rev() {
                self.part = (self.part << 1) | (value >> k & 1) as u8;
                self.filled += 1;
                if self.filled == 8 {
                    self.out.push(self.part);
                    if self.part == 0xff {
                        self.out.push(0);
                    }
                    self.filled = 0;
                }
            }
        }

        fn segment(&mut self, marker: u8, body: &[u8]) {
            self.out.extend([0xff, marker]);
            self.out.extend((body.len() as u16 + 2).to_be_bytes());
            self.out.extend(body);
        }

        /// Marque hors segment, après des bits à 1 jusqu'à l'octet entier.
        fn marker(&mut self, marker: u8) {
            while self.filled != 0 {
                self.put(1, 1);
            }
            self.out.extend([0xff, marker]);
        }

        /// Coefficient `v` précédé de `run` zéros.
        fn value(&mut self, codes: &[(u32, u32)], run: usize, v: i32) {
            let size = 32 - v.unsigned_abs().leading_zeros();
            let (code, length) = codes[run << 4 | size as usize];
            self.put(code, length);
            self.put((if v < 0 { v - 1 } else { v }) as u32, size);
        }
    }

    impl<'a> Jpeg<'a> {
        /// 4:2:2, sans quantification, tables écrites, sans reprise.
        pub(crate) fn new(w: usize, h: usize, luma: &'a [u8]) -> Jpeg<'a> {
            assert_eq!(luma.len(), w * h);
            Jpeg {
                w,
                h,
                luma,
                factors: S422,
                quant: 0,
                tables: true,
                restart: 0,
                grey: false,
            }
        }

        /// Échantillon de la composante `c`. La chrominance est arbitraire et contrastée : la moindre
        /// trace dans la luminance se verrait.
        fn sample(&self, c: usize, x: usize, y: usize) -> f32 {
            if c == 0 {
                f32::from(self.luma[y.min(self.h - 1) * self.w + x.min(self.w - 1)])
            } else if self.grey {
                128.0
            } else {
                [40.0, 210.0][(x / 5 + y / 3 + c) % 2]
            }
        }

        /// Coefficients quantifiés du bloc dont le coin est en (`x0`, `y0`), dans l'ordre de lecture.
        fn block(&self, c: usize, x0: usize, y0: usize, cos: &[f32], steps: &[u32]) -> Vec<i32> {
            let mut half = [0f32; 64];
            for y in 0..8 {
                for u in 0..8 {
                    half[y * 8 + u] = (0..8)
                        .map(|x| (self.sample(c, x0 + x, y0 + y) - 128.0) * cos[u * 8 + x])
                        .sum();
                }
            }
            ZIGZAG
                .iter()
                .map(|&k| {
                    let s: f32 = (0..8)
                        .map(|y| half[y * 8 + k % 8] * cos[k / 8 * 8 + y])
                        .sum();
                    (s / steps[k] as f32).round() as i32
                })
                .collect()
        }

        pub(crate) fn encode(&self) -> Vec<u8> {
            let n = self.factors.len();
            let steps = STEPS.map(|s| (s * self.quant as u32 / 100).clamp(1, 255));
            let mut b = Bits {
                out: Vec::new(),
                part: 0,
                filled: 0,
            };
            b.marker(0xd8);
            let mut body = vec![0];
            body.extend(ZIGZAG.iter().map(|&k| steps[k] as u8));
            b.segment(0xdb, &body);
            let mut body = vec![8];
            body.extend((self.h as u16).to_be_bytes());
            body.extend((self.w as u16).to_be_bytes());
            body.push(n as u8);
            for (c, (h, v)) in self.factors.iter().enumerate() {
                body.extend([c as u8 + 1, (h << 4 | v) as u8, 0]);
            }
            b.segment(0xc0, &body);
            // Code et longueur de chaque symbole.
            let codes = huffman().map(|(id, counts, symbols)| {
                if self.tables {
                    b.segment(0xc4, &[&[id][..], &counts, &symbols].concat());
                }
                let (mut codes, mut code, mut symbols) = (vec![(0, 0); 256], 0, symbols.iter());
                for (length, count) in (1..).zip(counts) {
                    for s in symbols.by_ref().take(usize::from(count)) {
                        codes[usize::from(*s)] = (code, length);
                        code += 1;
                    }
                    code <<= 1;
                }
                codes
            });
            if self.restart > 0 {
                b.segment(0xdd, &(self.restart as u16).to_be_bytes());
            }
            let mut body = vec![n as u8];
            for c in 0..n {
                body.extend([c as u8 + 1, if c == 0 { 0 } else { 0x11 }]);
            }
            body.extend([0, 63, 0]);
            b.segment(0xda, &body);
            let cos: Vec<f32> = (0..64)
                .map(|k| {
                    let (u, x) = ((k / 8) as f32, (k % 8) as f32);
                    let scale = if k < 8 { 0.125f32.sqrt() } else { 0.5 };
                    scale * ((2.0 * x + 1.0) * u * std::f32::consts::PI / 16.0).cos()
                })
                .collect();
            // Une composante seule est écrite bloc par bloc, quel que soit son facteur.
            let single = [(1, 1)];
            let factors = if n == 1 { &single[..] } else { self.factors };
            let (wide, high) = factors[0];
            let across = self.w.div_ceil(8 * wide);
            let mut last = vec![0; n];
            for m in 0..across * self.h.div_ceil(8 * high) {
                if self.restart > 0 && m > 0 && m % self.restart == 0 {
                    b.marker(0xd0 + ((m / self.restart - 1) % 8) as u8);
                    last.fill(0);
                }
                for (c, &(h, v)) in factors.iter().enumerate() {
                    let (dc, ac) = (&codes[c.min(1)], &codes[2 + c.min(1)]);
                    for k in 0..h * v {
                        let (x, y) = (m % across * h + k % h, m / across * v + k / h);
                        let z = self.block(c, 8 * x, 8 * y, &cos, &steps);
                        b.value(dc, 0, z[0] - last[c]);
                        last[c] = z[0];
                        let mut run = 0;
                        for &v in &z[1..] {
                            if v == 0 {
                                run += 1;
                                continue;
                            }
                            while run > 15 {
                                b.put(ac[0xf0].0, ac[0xf0].1);
                                run -= 16;
                            }
                            b.value(ac, run, v.clamp(-1023, 1023));
                            run = 0;
                        }
                        if run > 0 {
                            b.put(ac[0].0, ac[0].1);
                        }
                    }
                }
            }
            b.marker(0xd9);
            b.out
        }
    }

    /// Suite pseudo-aléatoire à graine fixe (non nulle).
    pub(crate) struct Random(pub u32);

    impl Random {
        pub(crate) fn next(&mut self) -> u32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 17;
            self.0 ^= self.0 << 5;
            self.0
        }

        /// Copie abîmée de `d` : jusqu'à six octets changés, ôtés ou ajoutés, une fois sur deux dans
        /// l'en-tête, et parfois une fin coupée.
        pub(crate) fn spoil(&mut self, d: &[u8]) -> Vec<u8> {
            let head = d.windows(2).position(|w| w == [0xff, 0xda]).unwrap() + 14;
            let mut d = d.to_vec();
            for _ in 0..=self.next() % 6 {
                let zone = if self.next() % 2 == 0 { head } else { d.len() };
                let k = self.next() as usize % zone.min(d.len());
                match self.next() % 7 {
                    0 => d[k] = self.next() as u8,
                    1 => d[k] ^= 1 << (self.next() % 8),
                    2 => d[k] = 0,
                    3 => d[k] = 0xff,
                    4 => d.insert(k, self.next() as u8),
                    5 if d.len() > 1 => _ = d.remove(k),
                    _ if self.next() % 4 == 0 => d.truncate(k.max(1)),
                    _ => {}
                }
            }
            d
        }
    }

    /// Luminance d'essai : dégradé, carreaux et bruit d'amplitude `noise`.
    pub(crate) fn scene(w: usize, h: usize, noise: u32) -> Vec<u8> {
        let mut r = Random(0x9e37_79b9);
        (0..w * h)
            .map(|k| {
                let (x, y) = (k % w, k / w);
                let tile = if (x / 11 + y / 7) % 2 == 0 { 40 } else { 0 };
                let base = 40 + x * 120 / w + y * 50 / h + tile;
                (base as u32 + r.next() % (2 * noise + 1)).saturating_sub(noise) as u8
            })
            .collect()
    }

    // --- Essais ---

    fn image() -> Vec<u8> {
        Jpeg::new(40, 24, &scene(40, 24, 20)).encode()
    }

    fn refused(d: &[u8], says: &str) {
        let e = check(d, 40, 24).unwrap_err();
        assert!(e.contains(says), "{e} ; attendu : {says}");
    }

    #[test]
    fn a_camera_image_passes_untouched_with_or_without_huffman_tables() {
        let luma = scene(40, 24, 20);
        for factors in ACCEPTED {
            for (tables, restart) in [(true, 0), (false, 0), (false, 2)] {
                let d = Jpeg {
                    factors,
                    tables,
                    restart,
                    ..Jpeg::new(40, 24, &luma)
                }
                .encode();
                assert_eq!(d.windows(2).any(|w| w == [0xff, 0xc4]), tables);
                let c = check(&d, 40, 24).unwrap();
                assert!(matches!(c, Cow::Borrowed(_)), "{factors:?}");
                // Fin de tampon quelconque : l'image n'est pas copiée.
                let long = [&d[..], &[0; 100]].concat();
                assert!(matches!(check(&long, 40, 24).unwrap(), Cow::Borrowed(_)));
            }
        }
    }

    #[test]
    fn a_missing_end_marker_is_added() {
        let d = image();
        let cut = &d[..d.len() - 2];
        assert_eq!(check(cut, 40, 24).unwrap(), d);
        let filled = [cut, &[0; 50]].concat();
        let filled = check(&filled, 40, 24).unwrap();
        assert_eq!(filled, [cut, &[0], &EOI].concat());
    }

    /// Image sans couleur dont le dernier octet codé est nul : il n'est pas pris pour du remplissage.
    #[test]
    fn a_last_byte_of_zero_belongs_to_the_image() {
        let d = (0..200)
            .map(|k| {
                Jpeg {
                    grey: true,
                    ..Jpeg::new(40, 24, &scene(40, 24, k))
                }
                .encode()
            })
            .find(|d| d[d.len() - 3] == 0)
            .expect("une image finit par un octet nul");
        let cut = &d[..d.len() - 2];
        assert_eq!(check(cut, 40, 24).unwrap(), d);
        let filled = [cut, &[0; 50]].concat();
        let filled = check(&filled, 40, 24).unwrap();
        assert!(filled.starts_with(cut));
        assert_eq!(SAMPLINGS.map(last_zeros), [1, 1, 1, 1, 1, 2, 1, 1]);
    }

    #[test]
    fn what_a_camera_does_not_send_is_refused_before_decoding() {
        let d = image();
        refused(&[], "vide");
        refused(&[0; 64], "pas une image JPEG");
        refused(&[0xff, 0xd8], "tronquée");
        refused(&[0xff; 64], "pas une image JPEG");
        refused(&[&[0xff, 0xd8][..], &[0xff; 64]].concat(), "tronquée");
        refused(&[&[0xff, 0xd8][..], &[0; 64]].concat(), "illisible");
        refused(&[0xff, 0xd8, 0xff, 0xd9], "illisible");
        // Autre taille que celle du mode, image géante comprise : aucune mémoire n'est réservée.
        let sof = d.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
        let with = |at: usize, v: &[u8]| {
            let mut d = d.clone();
            d[sof + at..sof + at + v.len()].copy_from_slice(v);
            d
        };
        refused(&with(5, &[0xff; 4]), "65535x65535");
        refused(&with(5, &[0; 4]), "0x0");
        refused(&with(5, &[0, 48]), "40x48");
        assert!(check(&d, 24, 40).is_err());
        refused(&with(4, &[12]), "12 bits");
        refused(&with(9, &[4]), "incohérent");
        // 4:4:0, que le décodeur refuse à tort ; chrominance plus fine que la luminance ; facteur nul.
        for bad in [0x12, 0x00, 0x44] {
            refused(&with(11, &[bad]), "échantillonnage");
        }
        for coding in [0xc2, 0xc3, 0xc9, 0xcf] {
            refused(&with(1, &[coding]), "codage JPEG non géré");
        }
        refused(&with(1, &[0xfe]), "sans en-tête de trame");
        let sos = d.windows(2).position(|w| w == [0xff, 0xda]).unwrap();
        let mut one = d.clone();
        one[sos + 4] = 1;
        refused(&one, "plusieurs balayages");
        let twice = [&d[..sof], &d[sof..sof + 19], &d[sof..]].concat();
        refused(&twice, "deux en-têtes");
    }

    /// Chaque longueur d'un en-tête coupé, puis des octets quelconques à graine fixe : jamais de panique.
    #[test]
    fn any_bytes_are_checked_without_a_panic() {
        let d = image();
        let sos = d.windows(2).position(|w| w == [0xff, 0xda]).unwrap();
        for n in 0..sos {
            assert!(check(&d[..n], 40, 24).is_err(), "{n} octets");
        }
        let mut r = Random(7);
        for _ in 0..20_000 {
            let mut v = r.spoil(&d);
            let _ = check(&v, 40, 24);
            v.fill_with(|| r.next() as u8);
            v.splice(..0, [0xff, 0xd8]);
            let _ = check(&v, 40, 24);
        }
    }

    #[test]
    fn a_panic_of_the_library_is_an_ordinary_error() {
        let d = image();
        let mut out = Vec::new();
        let mut run = |l: Library, d: &[u8]| decode_with(l, d, 40, 24, &mut out);
        assert_eq!(run(|_, _, _, _| Ok(()), &d), Ok(()));
        assert_eq!(
            run(|_, _, _, _| Err("motif".into()), &d),
            Err("motif".into())
        );
        let panics: Library = |_, _, _, _| panic!("panique simulée du décodeur");
        let e = run(panics, &d).unwrap_err();
        assert!(e.contains("a échoué"), "{e}");
        // Le contrôle passe avant : la bibliothèque n'est pas appelée.
        assert!(run(panics, &d[..20]).unwrap_err().contains("tronquée"));
    }
}
