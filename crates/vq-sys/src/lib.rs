//! `vq-sys` : crate système de VORQALUX, seule crate de couche 3 ou inférieure autorisée à
//! contenir `unsafe` (règle DEP-7 de `docs/product/SDK_ARCHITECTURE.md` § 5).
//!
//! Étape MIG-6 bis du plan de migration (§ 17) : les modules système de `vq-ffi` y sont déplacés
//! sans changement de comportement (mêmes appels système, mêmes arguments, mêmes replis sur les
//! plateformes sans l'appel, mêmes valeurs rendues), pour que le runtime de réception puisse
//! descendre dans `vorqalux-rx` (MIG-7) sans dépendre de `vq-ffi`. `vq-ffi` les réexporte sous
//! leurs anciens chemins.
//!
//! * [`affinity`] : épinglage du fil appelant sur des cœurs et relevé du cœur courant, en code
//!   sûr ; Android et Linux 64 bits pour l'épinglage, Android et Linux pour le relevé ;
//! * [`sysprobe`] : mémoire résidente et temps CPU du processus ;
//! * `raw` (privé) : les deux appels non sûrs de l'épinglage (`sched_setaffinity`,
//!   `sched_getcpu`), appelés seulement par [`affinity`].
//!
//! `unsafe` reste refusé par le lint du workspace (`unsafe_code = "deny"`) et n'est levé que
//! localement, avec une justification `SAFETY` par bloc : dans `raw` et dans
//! [`sysprobe::process_cpu_time_ns`] (`clock_gettime`). Aucun accès réseau ; seule lecture de
//! fichier : `/proc/self/status` ([`sysprobe::rss_bytes`]).

pub mod affinity;
mod raw;
pub mod sysprobe;
