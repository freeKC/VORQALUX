//! Aides communes des bibliothèques C de VORQALUX (`vorqalux_rx`, `vorqalux_tx`), étape MIG-10c
//! (nom provisoire `vq-capi`). Les deux bibliothèques ne s'exportent rien l'une à l'autre : cette
//! crate est liée statiquement dans chacune (aucun symbole `#[no_mangle]` ici, donc aucun symbole
//! commun ; chaque bibliothèque a sa propre dernière erreur par fil).
//!
//! Contenu :
//! * [`Fail`] et [`Res`] : erreur d'un appel (code de la table unique [`vq_abi::status`], message
//!   retenu comme dernière erreur du fil) ;
//! * [`call`] : exécution gardée d'un point d'entrée (une panique devient `VQ_E_INTERNAL`, jamais un
//!   déroulement à travers la frontière) ;
//! * lecture des arguments bruts : [`in_bytes`], [`in_str`], [`in_id`], [`read_in`] ; écriture des
//!   sorties : [`write_out`], [`write_str`], [`write_value`].
//!
//! `unsafe` : seulement dans les fonctions de lecture et d'écriture des arguments bruts, chacune
//! avec ses invariants (`# Safety`) et ses contrôles (pointeur nul, longueur, `struct_size`,
//! UTF-8) AVANT toute vue sur la mémoire de l'appelant.

#![allow(unsafe_code)]
#![deny(unsafe_op_in_unsafe_fn)]

use std::ffi::c_char;
use std::mem::size_of;
use std::panic::AssertUnwindSafe;

use vq_abi::status::{VQ_E_BUFFER_TOO_SMALL, VQ_E_INTERNAL, VQ_E_INVALID_ARGUMENT, VQ_OK};

/// Erreur d'un appel : code de retour et message (dernière erreur du fil).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fail {
    /// Code négatif de la table unique.
    pub status: i32,
    /// Message (non contractuel), conventionnellement préfixé d'un code entre crochets.
    pub message: String,
}

impl Fail {
    /// Nouvelle erreur.
    pub fn new(status: i32, message: impl Into<String>) -> Fail {
        Fail {
            status,
            message: message.into(),
        }
    }

    /// Argument refusé.
    pub fn arg(message: impl Into<String>) -> Fail {
        Fail::new(
            VQ_E_INVALID_ARGUMENT,
            format!("[INVALID_ARGUMENT] {}", message.into()),
        )
    }
}

/// Résultat d'un appel.
pub type Res<T> = Result<T, Fail>;

/// Exécute un point d'entrée : `f` rend un code (≥ 0) ou une [`Fail`], dont le message et le code
/// deviennent la dernière erreur du fil ; une panique devient `VQ_E_INTERNAL` (message « [INTERNAL] panique
/// rattrapée : … ») après `on_panic` (fermeture de la poignée concernée, par exemple).
pub fn call(f: impl FnOnce() -> Res<i32>, on_panic: impl FnOnce()) -> i32 {
    match vq_abi::guard(AssertUnwindSafe(f)) {
        Ok(Ok(code)) => code,
        Ok(Err(e)) => {
            vq_abi::set_last_status(e.status);
            vq_abi::set_last_error(e.message);
            e.status
        }
        Err(text) => {
            on_panic();
            vq_abi::set_last_status(VQ_E_INTERNAL);
            vq_abi::set_last_error(format!("[INTERNAL] panique rattrapée : {text}"));
            VQ_E_INTERNAL
        }
    }
}

/// Marque des poignées de réception (octet de poids fort, « R »).
pub const RX_HANDLE_TAG: u8 = 0x52;
/// Marque des poignées d'émission (octet de poids fort, « T »).
pub const TX_HANDLE_TAG: u8 = 0x54;
/// Bits du compteur sous la marque.
const HANDLE_BITS: u32 = 56;

/// Table de poignées MARQUÉES par sens (relecture MIG-10, C3) : la poignée rendue à l'hôte est
/// `(marque << 56) | n`, `n` venant de la [`vq_abi::HandleTable`] (≥ 1, jamais réutilisé) ; une
/// poignée d'une autre marque (l'autre sens, ou inventée) est introuvable. Les poignées restent
/// sous `i64::MAX` (marques < 0x80) : sans signe pour le JNI.
pub struct TaggedTable<T> {
    tag: u8,
    table: vq_abi::HandleTable<T>,
}

impl<T> TaggedTable<T> {
    /// Table vide de marque `tag` (< 0x80).
    pub const fn new(tag: u8) -> Self {
        assert!(tag < 0x80 && tag != 0);
        TaggedTable {
            tag,
            table: vq_abi::HandleTable::new(),
        }
    }

    fn id(&self, h: u64) -> Option<u64> {
        (h >> HANDLE_BITS == u64::from(self.tag)).then_some(h & ((1 << HANDLE_BITS) - 1))
    }

    /// Enregistre `value` ; rend la poignée marquée, ou rend `value` si le compteur dépasse
    /// 2⁵⁶ − 1 (jamais en pratique).
    pub fn insert(&self, value: T) -> Result<u64, T> {
        let n = self.table.insert(value);
        if n >> HANDLE_BITS != 0 {
            return Err(self.table.remove_if(n, |_| true).expect("entrée insérée"));
        }
        Ok((u64::from(self.tag) << HANDLE_BITS) | n)
    }

    /// Voir [`vq_abi::HandleTable::find_map`] ; poignée d'une autre marque : `None`.
    pub fn find_map<R>(&self, h: u64, f: impl FnOnce(&T) -> Option<R>) -> Option<R> {
        self.table.find_map(self.id(h)?, f)
    }

    /// Voir [`vq_abi::HandleTable::remove_if`] ; poignée d'une autre marque : `None`.
    pub fn remove_if(&self, h: u64, keep_out: impl Fn(&T) -> bool) -> Option<T> {
        self.table.remove_if(self.id(h)?, keep_out)
    }

    /// Nombre d'entrées.
    pub fn len(&self) -> usize {
        self.table.len()
    }

    /// Vrai si la table est vide.
    pub fn is_empty(&self) -> bool {
        self.table.is_empty()
    }
}

/// Vrai si une bibliothèque de version `lib_major.lib_minor` sert un hôte qui exige
/// `major.min_minor` : même majeur, mineur de la bibliothèque au moins égal.
pub fn abi_accepts(major: u32, min_minor: u32, lib_major: u32, lib_minor: u32) -> bool {
    major == lib_major && lib_minor.checked_sub(min_minor).is_some()
}

/// Octets empruntés `ptr[..len]` ; `len == 0` : tranche vide (même avec `ptr` nul).
///
/// # Safety
/// Si `len > 0`, `ptr` doit désigner `len` octets lisibles qui restent valides et ne sont pas
/// modifiés pendant toute la durée d'emploi de la tranche rendue (l'appel C en cours) : c'est le
/// contrat des tampons d'entrée de `vorqalux.h`. Les contrôles faits ici (nul, longueur ≤
/// `isize::MAX`) ne peuvent pas vérifier ce contrat.
pub unsafe fn in_bytes<'a>(ptr: *const u8, len: usize, what: &str) -> Res<&'a [u8]> {
    if len == 0 {
        return Ok(&[]);
    }
    if ptr.is_null() {
        return Err(Fail::arg(format!(
            "{what} : pointeur nul pour {len} octets"
        )));
    }
    if len > isize::MAX as usize {
        return Err(Fail::arg(format!("{what} : longueur {len} aberrante")));
    }
    // SAFETY : `ptr` non nul, `len` ≤ isize::MAX, octets lisibles et non modifiés pendant
    // l'appel (contrat de l'appelant, ci-dessus) ; alignement de `u8` : 1.
    Ok(unsafe { std::slice::from_raw_parts(ptr, len) })
}

/// Chaîne UTF-8 empruntée `ptr[..len]` (sans zéro terminal exigé) ; refus si non UTF-8.
///
/// # Safety
/// Celle de [`in_bytes`].
pub unsafe fn in_str<'a>(ptr: *const c_char, len: usize, what: &str) -> Res<&'a str> {
    // SAFETY : contrat de `in_bytes`, transmis à l'appelant.
    let b = unsafe { in_bytes(ptr.cast::<u8>(), len, what) }?;
    std::str::from_utf8(b).map_err(|e| Fail::arg(format!("{what} : chaîne non UTF-8 ({e})")))
}

/// Identifiant de 32 octets (session, manifeste).
///
/// # Safety
/// `ptr` nul, ou 32 octets lisibles pendant l'appel.
pub unsafe fn in_id(ptr: *const u8, what: &str) -> Res<[u8; 32]> {
    if ptr.is_null() {
        return Err(Fail::arg(format!("{what} : pointeur nul")));
    }
    // SAFETY : `ptr` non nul désigne 32 octets lisibles (contrat) ; lecture sans alignement exigé.
    Ok(unsafe { std::ptr::read_unaligned(ptr.cast::<[u8; 32]>()) })
}

/// Structure C versionnée par son premier champ `uint32_t struct_size` (règle de `vorqalux.h`,
/// relecture MIG-10, C6) :
/// * en ENTRÉE, la bibliothèque admet toute taille de [`Self::MIN_SIZE`] (version 3.0) à sa propre
///   taille et complète les champs absents par des zéros (défauts) ; au-delà de sa taille, les
///   octets d'une version plus récente doivent être NULS (sinon refus : un champ que cette
///   bibliothèque ne connaît pas ne doit pas être ignoré en silence) ;
/// * en SORTIE, elle exige au moins [`Self::MIN_SIZE`], écrit `min(struct_size, sa taille)`
///   octets et met ce nombre dans `struct_size` : l'hôte sait quels champs sont remplis.
///
/// # Safety
/// Le type est `repr(C)`, son premier champ est le `u32` `struct_size`, et tous ses champs sont des
/// entiers, des flottants, des tableaux de ceux-ci ou des pointeurs bruts : toute suite d'octets,
/// en particulier le motif nul ou une copie partielle complétée de zéros, en est une valeur valide.
pub unsafe trait CStruct: Copy {
    /// Taille de la version 3.0 (minimum admis), figée.
    const MIN_SIZE: usize;
}

fn too_small(what: &str, size: usize, min: usize) -> Fail {
    Fail::arg(format!(
        "{what} : struct_size {size} inférieur à {min} (version 3.0)"
    ))
}

/// Lit `struct_size` en tête de `ptr` (non nul).
///
/// # Safety
/// `ptr` non nul, 4 octets lisibles.
unsafe fn struct_size<T>(ptr: *const T) -> usize {
    // SAFETY : contrat de la fonction ; lecture sans alignement exigé.
    unsafe { std::ptr::read_unaligned(ptr.cast::<u32>()) as usize }
}

/// Structure d'entrée (règle de [`CStruct`]) : lit `min(struct_size, taille connue)` octets,
/// complète par des zéros, refuse des octets non nuls au-delà de la taille connue.
///
/// # Safety
/// `ptr` nul, ou au moins `struct_size` octets lisibles pendant l'appel, dont les 4 premiers sont
/// `struct_size` ; les champs pointeurs de `T` ne sont pas déréférencés ici.
pub unsafe fn read_in<T: CStruct>(ptr: *const T, what: &str) -> Res<T> {
    if ptr.is_null() {
        return Err(Fail::arg(format!("{what} : pointeur nul")));
    }
    // SAFETY : `ptr` non nul, `struct_size` en tête (contrat).
    let size = unsafe { struct_size(ptr) };
    if size < T::MIN_SIZE {
        return Err(too_small(what, size, T::MIN_SIZE));
    }
    let known = size_of::<T>();
    if size > known {
        // SAFETY : `size` octets lisibles depuis `ptr` (contrat) ; vue en lecture seule des octets
        // au-delà de la taille connue, gardée pendant ce contrôle seulement ; alignement de `u8`.
        let extra =
            unsafe { std::slice::from_raw_parts(ptr.cast::<u8>().add(known), size - known) };
        if extra.iter().any(|&b| b != 0) {
            return Err(Fail::arg(format!(
                "{what} : struct_size {size} : champs d'une version plus récente (au-delà de \
                 {known} octets) non nuls, inconnus de cette bibliothèque"
            )));
        }
    }
    let n = size.min(known);
    let mut v = std::mem::MaybeUninit::<T>::zeroed();
    // SAFETY : `n` ≤ `size` octets lisibles depuis `ptr` et `n` ≤ size_of::<T>() inscriptibles
    // dans `v` ; pas de recouvrement ; `T: CStruct` : la valeur partiellement copiée et complétée
    // de zéros est valide.
    unsafe {
        std::ptr::copy_nonoverlapping(ptr.cast::<u8>(), v.as_mut_ptr().cast::<u8>(), n);
        Ok(v.assume_init())
    }
}

/// Contrôle AVANT tout travail d'une structure de sortie : pointeur non nul, `struct_size` ≥
/// [`CStruct::MIN_SIZE`] (rien n'est écrit). Une action (préparation, démarrage, finalisation)
/// n'est ainsi jamais faite pour un résultat qui ne pourrait pas être rendu.
///
/// # Safety
/// `ptr` nul, ou au moins 4 octets lisibles (`struct_size`).
pub unsafe fn check_out<T: CStruct>(ptr: *const T, what: &str) -> Res<()> {
    if ptr.is_null() {
        return Err(Fail::arg(format!("{what} : pointeur nul")));
    }
    // SAFETY : `ptr` non nul, `struct_size` en tête (contrat).
    let size = unsafe { struct_size(ptr) };
    if size < T::MIN_SIZE {
        return Err(too_small(what, size, T::MIN_SIZE));
    }
    Ok(())
}

/// Structure de sortie (règle de [`CStruct`]) : écrit `min(struct_size, taille connue)` octets de
/// `value`, dont le `struct_size` devient ce nombre ; les octets de l'hôte au-delà ne sont pas
/// touchés.
///
/// # Safety
/// `ptr` nul, ou au moins `struct_size` octets inscriptibles pendant l'appel, dont les 4 premiers
/// sont `struct_size`.
pub unsafe fn write_out<T: CStruct>(ptr: *mut T, value: T, what: &str) -> Res<()> {
    // SAFETY : contrat de la fonction.
    unsafe { check_out(ptr, what) }?;
    // SAFETY : `ptr` non nul (contrôlé), `struct_size` en tête.
    let n = unsafe { struct_size(ptr) }.min(size_of::<T>());
    let mut v = value;
    // SAFETY : `v` est une variable locale de type `T` dont le premier champ est le `u32`
    // `struct_size` (contrat de `CStruct`) ; puis `n` octets lus de `v` et écrits dans les `n`
    // ≤ `struct_size` octets inscriptibles de l'hôte, sans recouvrement ni référence Rust sur
    // la mémoire de l'hôte.
    unsafe {
        std::ptr::write_unaligned((&mut v as *mut T).cast::<u32>(), n as u32);
        std::ptr::copy_nonoverlapping((&v as *const T).cast::<u8>(), ptr.cast::<u8>(), n);
    }
    Ok(())
}

/// Copie `src` au début de la mémoire de l'appelant `dst` (`cap` octets) par pointeur brut :
/// aucune référence Rust n'est créée sur cette mémoire (elle peut être non initialisée).
///
/// # Safety
/// `dst` nul, ou `cap` octets inscriptibles pendant l'appel, sans recouvrement avec `src`.
pub unsafe fn write_bytes(dst: *mut u8, cap: usize, src: &[u8]) -> Res<()> {
    if dst.is_null() {
        return Err(Fail::arg("tampon : pointeur nul"));
    }
    if src.len() > cap {
        return Err(Fail::new(
            VQ_E_BUFFER_TOO_SMALL,
            format!(
                "[BUFFER_TOO_SMALL] {} octets à écrire, {cap} fournis",
                src.len()
            ),
        ));
    }
    // SAFETY : `dst` non nul désigne `cap` ≥ `src.len()` octets inscriptibles qui ne recouvrent
    // pas `src` (contrat) ; copie octet à octet sans alignement exigé ni lecture de `dst`.
    unsafe { std::ptr::copy_nonoverlapping(src.as_ptr(), dst, src.len()) };
    Ok(())
}

/// Valeur scalaire de sortie (`*out = value`).
///
/// # Safety
/// `ptr` nul, ou un `T` inscriptible pendant l'appel.
pub unsafe fn write_value<T: Copy>(ptr: *mut T, value: T, what: &str) -> Res<()> {
    if ptr.is_null() {
        return Err(Fail::arg(format!("{what} : pointeur nul")));
    }
    // SAFETY : `ptr` non nul désigne un `T` inscriptible (contrat) ; écriture sans alignement exigé.
    unsafe { std::ptr::write_unaligned(ptr, value) };
    Ok(())
}

/// Sortie d'un texte en deux temps : `*needed` (si non nul) reçoit `text.len() + 1` (zéro terminal
/// compris) ; si `cap` suffit, le texte et un zéro sont écrits dans `buf` et le code est
/// `VQ_OK`, sinon rien n'est écrit et le code est `VQ_E_BUFFER_TOO_SMALL` (dernière erreur
/// renseignée). `buf` nul n'est admis qu'avec `cap == 0`.
///
/// # Safety
/// `buf` nul, ou `cap` octets inscriptibles pendant l'appel ; `needed` nul, ou un `size_t`
/// inscriptible.
pub unsafe fn write_str(text: &str, buf: *mut c_char, cap: usize, needed: *mut usize) -> Res<i32> {
    let n = text.len() + 1;
    if !needed.is_null() {
        // SAFETY : `needed` non nul désigne un `size_t` inscriptible (contrat).
        unsafe { std::ptr::write_unaligned(needed, n) };
    }
    if buf.is_null() && cap > 0 {
        return Err(Fail::arg(format!("buf : pointeur nul pour {cap} octets")));
    }
    if cap < n {
        return Err(Fail::new(
            VQ_E_BUFFER_TOO_SMALL,
            format!("[BUFFER_TOO_SMALL] {n} octets nécessaires, {cap} fournis"),
        ));
    }
    // SAFETY : `buf` non nul (cap ≥ n ≥ 1) désigne `cap` ≥ n octets inscriptibles (contrat) ;
    // aucune autre référence Rust à cette mémoire pendant la copie.
    let dst = unsafe { std::slice::from_raw_parts_mut(buf.cast::<u8>(), n) };
    let written = vq_abi::copy_out(text.as_bytes(), &mut dst[..n - 1]);
    debug_assert_eq!(written, n - 1);
    dst[n - 1] = 0;
    Ok(VQ_OK)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vq_abi::status::VQ_E_INVALID_ARGUMENT as INVAL;

    #[derive(Clone, Copy, Debug, PartialEq)]
    #[repr(C)]
    struct S {
        struct_size: u32,
        a: u32,
        p: *const u8,
    }

    #[test]
    fn strings_and_bytes_are_checked_before_any_view() {
        unsafe {
            assert_eq!(in_bytes(std::ptr::null(), 0, "x").unwrap(), &[] as &[u8]);
            assert_eq!(
                in_bytes(std::ptr::null(), 3, "x").unwrap_err().status,
                INVAL
            );
            let s = "état";
            assert_eq!(in_str(s.as_ptr().cast(), s.len(), "x").unwrap(), "état");
            let bad = [0xC3u8, 0x28];
            let e = in_str(bad.as_ptr().cast(), 2, "chemin").unwrap_err();
            assert_eq!(e.status, INVAL);
            assert!(e.message.contains("non UTF-8"), "{}", e.message);
            assert_eq!(in_id(std::ptr::null(), "id").unwrap_err().status, INVAL);
            let id = [7u8; 32];
            assert_eq!(in_id(id.as_ptr(), "id").unwrap(), id);
        }
    }

    // SAFETY : `S` est repr(C), `struct_size` en tête, champs entiers et pointeur brut.
    unsafe impl CStruct for S {
        const MIN_SIZE: usize = 8;
    }

    /// Relecture MIG-10, C6 : taille plus petite (version antérieure) complétée de zéros, taille
    /// plus grande admise si les octets inconnus sont nuls, refusée sinon ; en sortie, écriture
    /// de `min(struct_size, taille connue)` octets et `struct_size` rendu.
    #[test]
    fn struct_size_rule_in_both_directions() {
        let full = S {
            struct_size: size_of::<S>() as u32,
            a: 5,
            p: 0x1234 as *const u8,
        };
        unsafe {
            assert_eq!(read_in(&full, "s").unwrap(), full);
            // Version antérieure (8 octets) : `p` absent, lu nul.
            let older = S {
                struct_size: 8,
                ..full
            };
            let got = read_in(&older, "s").unwrap();
            assert_eq!((got.struct_size, got.a, got.p), (8, 5, std::ptr::null()));
            // Sous le minimum : refus.
            let short = S {
                struct_size: 4,
                ..full
            };
            assert_eq!(read_in(&short, "s").unwrap_err().status, INVAL);
            assert_eq!(
                read_in(std::ptr::null::<S>(), "s").unwrap_err().status,
                INVAL
            );
            // Version plus récente : octets en plus nuls admis, non nuls refusés.
            #[repr(C)]
            struct Newer {
                s: S,
                extra: u64,
            }
            let mut newer = Newer {
                s: S {
                    struct_size: size_of::<Newer>() as u32,
                    ..full
                },
                extra: 0,
            };
            assert_eq!(read_in(&newer.s, "s").unwrap().a, 5);
            newer.extra = 1;
            let e = read_in(&newer.s, "s").unwrap_err();
            assert_eq!(e.status, INVAL);
            assert!(e.message.contains("plus récente"), "{}", e.message);
            // Sortie trop petite : refus, rien d'écrit.
            let mut out = S {
                struct_size: 4,
                a: 0,
                p: std::ptr::null(),
            };
            assert_eq!(write_out(&mut out, full, "o").unwrap_err().status, INVAL);
            assert_eq!(out.a, 0, "rien d'écrit");
            // Sortie d'une version antérieure : 8 octets écrits, `p` intact, struct_size = 8.
            let mut older_out = S {
                struct_size: 8,
                a: 0,
                p: 0x9 as *const u8,
            };
            write_out(&mut older_out, full, "o").unwrap();
            assert_eq!(
                (older_out.struct_size, older_out.a, older_out.p),
                (8, 5, 0x9 as *const u8)
            );
            // Sortie d'une version plus récente : taille connue écrite, reste intact.
            let mut newer_out = Newer {
                s: S {
                    struct_size: size_of::<Newer>() as u32,
                    a: 0,
                    p: std::ptr::null(),
                },
                extra: 77,
            };
            write_out(&mut newer_out.s, full, "o").unwrap();
            assert_eq!(newer_out.s, full);
            assert_eq!(newer_out.extra, 77);
        }
    }

    #[test]
    fn text_output_in_two_steps() {
        let mut needed = 0usize;
        unsafe {
            let e = write_str("abc", std::ptr::null_mut(), 0, &mut needed).unwrap_err();
            assert_eq!((e.status, needed), (VQ_E_BUFFER_TOO_SMALL, 4));
            let mut small = [b'x' as c_char; 3];
            let e = write_str("abc", small.as_mut_ptr(), 3, &mut needed).unwrap_err();
            assert_eq!(e.status, VQ_E_BUFFER_TOO_SMALL);
            assert!(small.iter().all(|&c| c == b'x' as c_char), "rien d'écrit");
            let mut buf = [b'x' as c_char; 5];
            assert_eq!(
                write_str("abc", buf.as_mut_ptr(), 5, &mut needed),
                Ok(VQ_OK)
            );
            assert_eq!(&buf[..4], &[97, 98, 99, 0]);
            assert_eq!(buf[4], b'x' as c_char);
            // `needed` facultatif ; `buf` nul avec une capacité : refus.
            assert_eq!(
                write_str("", buf.as_mut_ptr(), 1, std::ptr::null_mut()),
                Ok(VQ_OK)
            );
            assert_eq!(
                write_str("a", std::ptr::null_mut(), 9, std::ptr::null_mut())
                    .unwrap_err()
                    .status,
                INVAL
            );
        }
    }

    #[test]
    fn handles_are_tagged_by_direction() {
        static RX: TaggedTable<u32> = TaggedTable::new(RX_HANDLE_TAG);
        static TX: TaggedTable<u32> = TaggedTable::new(TX_HANDLE_TAG);
        let r = RX.insert(7).unwrap();
        let t = TX.insert(9).unwrap();
        assert_eq!(r >> 56, 0x52);
        assert_eq!(t >> 56, 0x54);
        assert!(r < i64::MAX as u64 && t < i64::MAX as u64);
        assert_eq!(RX.find_map(r, |v| Some(*v)), Some(7));
        // La poignée de l'autre sens, de même numéro, est introuvable.
        assert_eq!(RX.find_map(t, |v| Some(*v)), None);
        assert_eq!(TX.find_map(r, |v| Some(*v)), None);
        assert_eq!(RX.remove_if(t, |_| true), None);
        assert_eq!(RX.find_map(r & 0x00FF_FFFF_FFFF_FFFF, |v| Some(*v)), None);
        assert_eq!(RX.remove_if(r, |_| true), Some(7));
    }

    #[test]
    fn abi_check_rule() {
        assert!(abi_accepts(3, 0, 3, 0));
        assert!(abi_accepts(3, 1, 3, 2));
        assert!(!abi_accepts(3, 3, 3, 2));
        assert!(!abi_accepts(2, 0, 3, 0));
    }

    #[test]
    fn a_panic_becomes_an_internal_error_and_a_message() {
        let mut closed = false;
        let code = call(|| panic!("boum"), || closed = true);
        assert_eq!(code, VQ_E_INTERNAL);
        assert!(closed);
        assert_eq!(vq_abi::last_error(), "[INTERNAL] panique rattrapée : boum");
        assert_eq!(call(|| Err(Fail::arg("x")), || ()), INVAL);
        assert_eq!(vq_abi::last_error(), "[INVALID_ARGUMENT] x");
        assert_eq!(call(|| Ok(3), || ()), 3);
    }
}
