//! Reed-Solomon RS(n,k) systématique raccourci sur GF(256) (DOSSIER §5 et §4.5).
//!
//! Code parent RS(255, 255-(n-k)), polynôme primitif 0x11d, alpha = 2, racines
//! alpha^0..alpha^(n-k-1). Le mot de code est rangé coefficients de haut degré d'abord :
//! l'octet d'indice `i` est le coefficient de x^(n-1-i). La parité est le reste de la division
//! de msg(x)·x^(n-k) par le générateur, exactement comme `rs_encode` de l'oracle Python ; le
//! raccourcissement (préfixe de zéros) n'a donc aucun effet sur les octets émis.
//!
//! Pourquoi une implémentation maison plutôt que la crate `reed-solomon` 0.2.1 : cette crate
//! reproduit bien les fixtures et gère les effacements (évalué, et conservée comme oracle
//! différentiel dans les tests), mais elle panique sur une position d'effacement hors du mot,
//! prend des positions `u8`, renvoie un tampon au lieu de corriger en place, copie des
//! polynômes de taille fixe à chaque opération et n'est plus maintenue (édition 2015). Ici :
//! aucune panique sur entrée arbitraire, correction en place et transactionnelle (le tampon
//! n'est modifié qu'en cas de succès), re-vérification complète du mot corrigé et chemin
//! rapide sans calcul de syndromes quand le mot reçu est déjà valide.
//!
//! Décodage : syndromes, Berlekamp-Massey initialisé par le localisateur d'effacements
//! (variante de Blahut), recherche de Chien restreinte aux positions réelles du code raccourci,
//! magnitudes par Forney, puis contrôle que le résultat est un mot de code. Garantie : si
//! 2·erreurs + effacements <= n-k, le mot émis est restitué ; sinon le décodeur renvoie une
//! erreur ou, rarement, un autre mot de code valide à distance <= (n-k)/2 (mauvaise correction
//! inhérente à tout décodeur à distance bornée, d'où le CRC obligatoire au-dessus).

use std::sync::OnceLock;

use crate::gf::{self, MUL};

/// Longueur maximale d'un mot de code sur GF(256).
pub const MAX_N: usize = 255;

/// Espace de travail des polynômes du décodeur : le degré d'un terme x^m·B(x) reste inférieur
/// à 2·255, ce qui borne tous les indices sans test dynamique coûteux.
const POLY_LEN: usize = 2 * MAX_N + 2;

/// Erreurs du codec Reed-Solomon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RsError {
    #[error("paramètres RS invalides n={n}, k={k} : exigé 1 <= k < n <= 255")]
    InvalidParameters { n: usize, k: usize },
    #[error("message de {got} octets, {expected} attendus")]
    MessageLength { expected: usize, got: usize },
    #[error("mot de code de {got} octets, {expected} attendus")]
    CodewordLength { expected: usize, got: usize },
    #[error("position d'effacement {position} hors d'un mot de {n} octets")]
    ErasureOutOfRange { position: usize, n: usize },
    #[error("{count} effacements dépassent la capacité de {max}")]
    TooManyErasures { count: usize, max: usize },
    #[error("mot de code non corrigible")]
    Uncorrectable,
}

/// Codec RS(n,k) raccourci ; immuable, partageable entre fils d'exécution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RsCodec {
    n: usize,
    k: usize,
    /// Générateur g(x) = prod (x - alpha^i), haut degré d'abord, unitaire (`gen[0] == 1`).
    gen: Vec<u8>,
}

impl RsCodec {
    /// Construit RS(n,k) ; exige 1 <= k < n <= 255.
    pub fn new(n: usize, k: usize) -> Result<RsCodec, RsError> {
        if k == 0 || k >= n || n > MAX_N {
            return Err(RsError::InvalidParameters { n, k });
        }
        Ok(Self::build(n, k))
    }

    fn build(n: usize, k: usize) -> RsCodec {
        let nsym = n - k;
        let mut gen = vec![1u8];
        for i in 0..nsym {
            let root = gf::alpha_pow(i);
            let mut next = vec![0u8; gen.len() + 1];
            for (j, &c) in gen.iter().enumerate() {
                next[j] ^= c;
                next[j + 1] ^= gf::mul(c, root);
            }
            gen = next;
        }
        RsCodec { n, k, gen }
    }

    /// Longueur du mot de code.
    pub fn n(&self) -> usize {
        self.n
    }

    /// Longueur du message.
    pub fn k(&self) -> usize {
        self.k
    }

    /// Nombre d'octets de parité n-k.
    pub fn parity_len(&self) -> usize {
        self.n - self.k
    }

    /// Coefficients du polynôme générateur, haut degré d'abord.
    pub fn generator(&self) -> &[u8] {
        &self.gen
    }

    /// Reste de msg(x)·x^(n-k) modulo g(x), par registre à décalage. Préconditions internes :
    /// `msg.len() == k` et `parity.len() == n-k`.
    fn parity_into(&self, msg: &[u8], parity: &mut [u8]) {
        let g = &self.gen[1..];
        let nsym = g.len();
        debug_assert_eq!(parity.len(), nsym);
        parity.fill(0);
        for &m in msg {
            let row = &MUL[(m ^ parity[0]) as usize];
            for j in 0..nsym - 1 {
                parity[j] = parity[j + 1] ^ row[g[j] as usize];
            }
            parity[nsym - 1] = row[g[nsym - 1] as usize];
        }
    }

    /// Encode `msg` (k octets) dans `out` (n octets) : message puis parité.
    pub fn encode_into(&self, msg: &[u8], out: &mut [u8]) -> Result<(), RsError> {
        if msg.len() != self.k {
            return Err(RsError::MessageLength {
                expected: self.k,
                got: msg.len(),
            });
        }
        if out.len() != self.n {
            return Err(RsError::CodewordLength {
                expected: self.n,
                got: out.len(),
            });
        }
        let (head, tail) = out.split_at_mut(self.k);
        head.copy_from_slice(msg);
        self.parity_into(msg, tail);
        Ok(())
    }

    /// Variante faillible de [`RsCodec::encode`].
    pub fn try_encode(&self, msg: &[u8]) -> Result<Vec<u8>, RsError> {
        let mut out = vec![0u8; self.n];
        self.encode_into(msg, &mut out)?;
        Ok(out)
    }

    /// Encode un message de k octets en mot de n octets.
    ///
    /// # Panics
    /// Si `msg.len() != k` : erreur de programmation de l'appelant, jamais une donnée reçue.
    /// Utiliser [`RsCodec::try_encode`] pour une variante faillible.
    pub fn encode(&self, msg: &[u8]) -> Vec<u8> {
        match self.try_encode(msg) {
            Ok(word) => word,
            Err(e) => panic!("RsCodec::encode : {e}"),
        }
    }

    /// Vrai si `word` est un mot de code de ce codec (longueur comprise).
    pub fn is_codeword(&self, word: &[u8]) -> bool {
        if word.len() != self.n {
            return false;
        }
        let mut parity = [0u8; MAX_N];
        let nsym = self.parity_len();
        self.parity_into(&word[..self.k], &mut parity[..nsym]);
        parity[..nsym] == word[self.k..]
    }

    /// Corrige `codeword` en place. `erasures` = positions (0..n) déclarées effacées ; les
    /// doublons sont fusionnés. Succès garanti si 2·erreurs + effacements <= n-k ; sinon `Err`
    /// (ou mauvaise correction vers un autre mot valide, voir la documentation du module).
    /// En cas d'erreur, `codeword` n'est pas modifié. Retourne le nombre d'octets modifiés.
    pub fn decode(&self, codeword: &mut [u8], erasures: &[usize]) -> Result<usize, RsError> {
        let n = self.n;
        let k = self.k;
        let nsym = n - k;
        if codeword.len() != n {
            return Err(RsError::CodewordLength {
                expected: n,
                got: codeword.len(),
            });
        }
        let mut erased = [false; MAX_N];
        let mut erasure_count = 0usize;
        for &position in erasures {
            if position >= n {
                return Err(RsError::ErasureOutOfRange { position, n });
            }
            if !erased[position] {
                erased[position] = true;
                erasure_count += 1;
            }
        }
        if erasure_count > nsym {
            return Err(RsError::TooManyErasures {
                count: erasure_count,
                max: nsym,
            });
        }

        // Chemin rapide : un mot valide (cas dominant en réception) coûte un ré-encodage de
        // k octets, sans syndromes ni allocation.
        let mut parity = [0u8; MAX_N];
        self.parity_into(&codeword[..k], &mut parity[..nsym]);
        if parity[..nsym] == codeword[k..] {
            return Ok(0);
        }

        // Travail sur une copie : le tampon de l'appelant n'est touché qu'après validation.
        let mut word = [0u8; MAX_N];
        word[..n].copy_from_slice(codeword);
        let changed = self.correct(&mut word[..n], &erased[..n], erasure_count)?;
        codeword.copy_from_slice(&word[..n]);
        Ok(changed)
    }

    /// S_j = c(alpha^j), j = 0..n-k-1 (évaluation de Horner, une table par racine).
    fn syndromes(&self, word: &[u8], synd: &mut [u8]) {
        for (j, s) in synd.iter_mut().enumerate() {
            let row = &MUL[gf::alpha_pow(j) as usize];
            let mut acc = 0u8;
            for &c in word {
                acc = row[acc as usize] ^ c;
            }
            *s = acc;
        }
    }

    fn correct(
        &self,
        word: &mut [u8],
        erased: &[bool],
        erasure_count: usize,
    ) -> Result<usize, RsError> {
        let n = self.n;
        let nsym = self.parity_len();
        let v = erasure_count;

        let mut synd = [0u8; MAX_N];
        self.syndromes(word, &mut synd[..nsym]);
        if synd[..nsym].iter().all(|&s| s == 0) {
            return Ok(0);
        }

        // Localisateur d'effacements Γ(x) = prod (1 + X_p x), X_p = alpha^(n-1-p). Polynômes
        // du décodeur rangés par degré croissant.
        let mut lambda = [0u8; POLY_LEN];
        lambda[0] = 1;
        for (degree, p) in (0..n).filter(|&p| erased[p]).enumerate() {
            let x = gf::alpha_pow(n - 1 - p);
            for i in (1..=degree + 1).rev() {
                lambda[i] ^= gf::mul(lambda[i - 1], x);
            }
        }

        // Berlekamp-Massey sur les syndromes, démarré avec Λ = B = Γ et L = v : équivalent à
        // BM sur les syndromes de Forney, sans les calculer explicitement.
        let mut prev = lambda;
        let mut l = v;
        let mut shift = 1usize;
        let mut prev_discrepancy = 1u8;
        for r in v..nsym {
            let mut d = 0u8;
            for i in 0..=r {
                d ^= gf::mul(lambda[i], synd[r - i]);
            }
            if d == 0 {
                shift += 1;
                continue;
            }
            let inv_prev = gf::inv(prev_discrepancy).ok_or(RsError::Uncorrectable)?;
            let coef = gf::mul(d, inv_prev);
            if 2 * l <= r + v {
                let saved = lambda;
                add_scaled_shifted(&mut lambda, &prev, coef, shift, nsym);
                l = r + 1 + v - l;
                prev = saved;
                prev_discrepancy = d;
                shift = 1;
            } else {
                add_scaled_shifted(&mut lambda, &prev, coef, shift, nsym);
                shift += 1;
            }
            // L ne décroît jamais : dès que 2·(L-v) + v dépasse n-k, l'échec est acquis.
            if 2 * l > nsym + v {
                return Err(RsError::Uncorrectable);
            }
        }
        let lambda_degree = lambda.iter().rposition(|&c| c != 0).unwrap_or(0);
        if lambda_degree != l || 2 * l > nsym + v {
            return Err(RsError::Uncorrectable);
        }

        // Chien, limité aux n positions réelles : une racine dans la partie raccourcie (zéros
        // implicites) ferait manquer une racine et donc échouer le décodage, comme il se doit.
        let mut roots = [0usize; MAX_N];
        let mut is_root = [false; MAX_N];
        let mut root_count = 0usize;
        for (p, root_flag) in is_root.iter_mut().enumerate().take(n) {
            let x_inv = gf::alpha_pow_neg(n - 1 - p);
            let mut acc = 0u8;
            for i in (0..=l).rev() {
                acc = gf::mul(acc, x_inv) ^ lambda[i];
            }
            if acc == 0 {
                if root_count >= l {
                    return Err(RsError::Uncorrectable);
                }
                roots[root_count] = p;
                *root_flag = true;
                root_count += 1;
            }
        }
        if root_count != l || (0..n).any(|p| erased[p] && !is_root[p]) {
            return Err(RsError::Uncorrectable);
        }

        // Ω(x) = S(x)·Λ(x) mod x^(n-k).
        let mut omega = [0u8; MAX_N];
        for (i, o) in omega[..nsym].iter_mut().enumerate() {
            let mut acc = 0u8;
            for j in 0..=i.min(l) {
                acc ^= gf::mul(lambda[j], synd[i - j]);
            }
            *o = acc;
        }

        // Forney avec première racine alpha^0 : Y = X · Ω(X^-1) / Λ'(X^-1).
        let mut changed = 0usize;
        for &p in &roots[..root_count] {
            let e = n - 1 - p;
            let x = gf::alpha_pow(e);
            let x_inv = gf::alpha_pow_neg(e);
            let mut num = 0u8;
            for i in (0..nsym).rev() {
                num = gf::mul(num, x_inv) ^ omega[i];
            }
            // Dérivée formelle en caractéristique 2 : seuls les termes de degré impair restent.
            let x_inv2 = gf::mul(x_inv, x_inv);
            let mut power = 1u8;
            let mut den = 0u8;
            for i in (1..=l).step_by(2) {
                den ^= gf::mul(lambda[i], power);
                power = gf::mul(power, x_inv2);
            }
            let den_inv = gf::inv(den).ok_or(RsError::Uncorrectable)?;
            let magnitude = gf::mul(gf::mul(x, num), den_inv);
            if magnitude != 0 {
                word[p] ^= magnitude;
                changed += 1;
            }
        }

        // Ne jamais rendre un mot invalide, quelle que soit la cause.
        if !self.is_codeword(word) {
            return Err(RsError::Uncorrectable);
        }
        Ok(changed)
    }
}

/// dst += coef · x^shift · src, en ne parcourant que les degrés utiles (`src` est de degré
/// <= `max_degree`) ; indices bornés par construction de `POLY_LEN`.
fn add_scaled_shifted(
    dst: &mut [u8; POLY_LEN],
    src: &[u8; POLY_LEN],
    coef: u8,
    shift: usize,
    max_degree: usize,
) {
    let row = &MUL[coef as usize];
    let end = (max_degree + 1).min(POLY_LEN.saturating_sub(shift));
    for i in 0..end {
        dst[i + shift] ^= row[src[i] as usize];
    }
}

/// Codec RS(96,60) du micro-paquet V1.
pub fn v1() -> &'static RsCodec {
    static CODEC: OnceLock<RsCodec> = OnceLock::new();
    CODEC.get_or_init(|| RsCodec::build(96, 60))
}

/// Codec RS(192,144) d'une moitié de paquet bulk V2.
pub fn v2_half() -> &'static RsCodec {
    static CODEC: OnceLock<RsCodec> = OnceLock::new();
    CODEC.get_or_init(|| RsCodec::build(192, 144))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameters_are_validated() {
        assert!(RsCodec::new(96, 60).is_ok());
        assert!(RsCodec::new(255, 254).is_ok());
        assert!(RsCodec::new(2, 1).is_ok());
        for (n, k) in [(0, 0), (10, 0), (10, 10), (10, 11), (256, 200), (300, 10)] {
            assert_eq!(RsCodec::new(n, k), Err(RsError::InvalidParameters { n, k }));
        }
    }

    #[test]
    fn generator_has_the_expected_roots() {
        let codec = v1();
        assert_eq!(codec.generator().len(), 37);
        for i in 0..36 {
            let x = gf::alpha_pow(i);
            let mut acc = 0u8;
            for &c in codec.generator() {
                acc = gf::mul(acc, x) ^ c;
            }
            assert_eq!(acc, 0, "alpha^{i} doit être racine");
        }
    }

    #[test]
    fn encoded_words_have_zero_syndromes() {
        let codec = v2_half();
        let msg: Vec<u8> = (0..144u32).map(|i| (i * 7 + 3) as u8).collect();
        let word = codec.encode(&msg);
        let mut synd = [0u8; 48];
        codec.syndromes(&word, &mut synd);
        assert_eq!(synd, [0u8; 48]);
        assert!(codec.is_codeword(&word));
    }

    #[test]
    fn length_errors_do_not_panic() {
        let codec = v1();
        assert_eq!(
            codec.try_encode(&[0; 59]),
            Err(RsError::MessageLength {
                expected: 60,
                got: 59
            })
        );
        let mut short = [0u8; 95];
        assert_eq!(
            codec.decode(&mut short, &[]),
            Err(RsError::CodewordLength {
                expected: 96,
                got: 95
            })
        );
        assert!(!codec.is_codeword(&[0u8; 97]));
    }
}
