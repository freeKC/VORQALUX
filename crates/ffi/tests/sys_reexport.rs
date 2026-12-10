//! Étape MIG-6 bis (`docs/product/SDK_ARCHITECTURE.md` § 17) : les modules système `affinity` et
//! `sysprobe` vivent dans la crate `vq-sys` ; `vq-ffi` les réexporte sous leurs anciens chemins
//! (`vq_ffi::affinity`, `vq_ffi::sysprobe`). Ce test vérifie à la compilation que chaque ancien
//! chemin désigne le MÊME élément (identité, pas une copie) : `meme(a, b)` exige que `a` et `b`
//! aient le même type d'élément de fonction, ce qui n'est vrai que pour une seule et même
//! fonction ; la constante a même type et même valeur.

fn meme<T>(_: T, _: T) {}

#[test]
fn anciens_chemins_designent_les_elements_de_vq_sys() {
    meme(
        vq_ffi::affinity::pin_current_thread,
        vq_sys::affinity::pin_current_thread,
    );
    meme(vq_ffi::affinity::current_cpu, vq_sys::affinity::current_cpu);
    meme(vq_ffi::affinity::supported, vq_sys::affinity::supported);
    meme(vq_ffi::sysprobe::rss_bytes, vq_sys::sysprobe::rss_bytes);
    meme(
        vq_ffi::sysprobe::process_cpu_time_ns,
        vq_sys::sysprobe::process_cpu_time_ns,
    );
    let ancien: usize = vq_ffi::affinity::MAX_CPUS;
    let nouveau: usize = vq_sys::affinity::MAX_CPUS;
    assert_eq!(ancien, nouveau);
    assert_eq!(nouveau, 1024);
}
