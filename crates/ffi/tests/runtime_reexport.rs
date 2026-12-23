//! Étape MIG-7a (`docs/product/SDK_ARCHITECTURE.md` § 17) : le runtime de réception (ancien
//! module `session` de `vq-ffi`) vit dans `vorqalux_rx::runtime` ; `vq-ffi` le réexporte sous
//! son ancien chemin `vq_ffi::session`, ainsi que les constantes `ABI_VERSION` et `ABI_MINOR`.
//! Ce test vérifie à la compilation que chaque ancien chemin désigne le MÊME élément (identité,
//! pas une copie) : `meme(a, b)` exige que `a` et `b` aient le même type d'élément de fonction,
//! ce qui n'est vrai que pour une seule et même fonction ; `meme_type::<A, B>()` n'admet que
//! `A = B`. Il vérifie aussi que `nativeVersion` annonce toujours le paquet `vq-ffi` et sa
//! version (valeurs figées dans le runtime depuis le déplacement).

fn meme<T>(_: T, _: T) {}

fn meme_type<A: Egal<B>, B>() {}

trait Egal<T> {}
impl<T> Egal<T> for T {}

#[test]
fn ancien_chemin_session_designe_le_runtime_de_vorqalux_rx() {
    meme_type::<vq_ffi::session::NativeSession, vorqalux_rx::runtime::NativeSession>();
    meme_type::<vq_ffi::session::Config, vorqalux_rx::runtime::Config>();
    meme_type::<vq_ffi::session::FfiError, vorqalux_rx::runtime::FfiError>();
    meme_type::<vq_ffi::session::Snapshot, vorqalux_rx::runtime::Snapshot>();
    meme_type::<vq_ffi::session::fast::FastSession, vorqalux_rx::runtime::fast::FastSession>();
    meme_type::<vq_ffi::session::fast::FastConfig, vorqalux_rx::runtime::fast::FastConfig>();
    meme_type::<vq_ffi::session::fast::FastSnapshot, vorqalux_rx::runtime::fast::FastSnapshot>();
    meme(
        vq_ffi::session::version_json,
        vorqalux_rx::runtime::version_json,
    );
    meme(
        vq_ffi::session::list_sessions_json,
        vorqalux_rx::runtime::list_sessions_json,
    );
    meme(
        vq_ffi::session::fast::sha256_file,
        vorqalux_rx::runtime::fast::sha256_file,
    );
}

#[test]
fn constantes_abi_inchangees() {
    let (ancien, nouveau): (u32, u32) = (vq_ffi::ABI_VERSION, vorqalux_rx::runtime::ABI_VERSION);
    assert_eq!(ancien, nouveau);
    assert_eq!(nouveau, 2);
    let (ancien, nouveau): (u32, u32) = (vq_ffi::ABI_MINOR, vorqalux_rx::runtime::ABI_MINOR);
    assert_eq!(ancien, nouveau);
    // 3 depuis REC-H-01 (champ `ruler_purity` de la configuration rapide) ; 4 depuis la
    // décision du 2026-12-12 (défaut de `ruler_purity` passé à 0.70) ; 5 depuis les champs
    // `symbols_needed` et `symbols_useful` de l'objet `progress` des instantanés ; 6 depuis la
    // fonction `nativeClassifyDelivered` (ADR 0019) ; 7 depuis que `symbols_needed` et
    // `symbols_useful` ne comptent plus le bourrage connu (ADR 0022).
    assert_eq!(nouveau, 7);
}

#[test]
fn version_annonce_le_paquet_vq_ffi() {
    let v = vq_ffi::session::version();
    assert_eq!(v.crate_name, env!("CARGO_PKG_NAME"));
    assert_eq!(v.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(v.abi, vq_ffi::ABI_VERSION);
    assert_eq!(v.abi_minor, vq_ffi::ABI_MINOR);
}
