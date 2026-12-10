//! Étape MIG-3 (`docs/product/SDK_ARCHITECTURE.md` § 17) : `CondFormat` est défini dans le module
//! de format `layout` et `KnownCell` dans le module de format `ff1::geometry` ; leurs anciens
//! chemins (`front`, racine de la crate, `calib::pilots`) les réexportent. Ce test vérifie à la
//! compilation que chaque chemin désigne le MÊME type (identité, pas une copie) : une fonction
//! identité ne compile que si les deux chemins désignent le même type.

use vq_fast::calib::pilots::KnownCell as KnownCellAncien;
use vq_fast::ff1::geometry::KnownCell;
use vq_fast::front::CondFormat as CondFormatAncien;
use vq_fast::layout::CondFormat;

#[allow(dead_code)]
fn cond_format_front(x: CondFormat) -> CondFormatAncien {
    x
}

#[allow(dead_code)]
fn cond_format_racine(x: CondFormat) -> vq_fast::CondFormat {
    x
}

#[allow(dead_code)]
fn known_cell_pilots(x: KnownCell) -> KnownCellAncien {
    x
}

#[test]
fn anciens_chemins_designent_les_types_des_modules_de_format() {
    use std::any::TypeId;
    assert_eq!(TypeId::of::<CondFormat>(), TypeId::of::<CondFormatAncien>());
    assert_eq!(
        TypeId::of::<CondFormat>(),
        TypeId::of::<vq_fast::CondFormat>()
    );
    assert_eq!(TypeId::of::<KnownCell>(), TypeId::of::<KnownCellAncien>());
    // Une valeur construite par un chemin s'emploie telle quelle par l'autre.
    let ancien: CondFormatAncien = vq_fast::ff1::cond_format(2);
    let nouveau: CondFormat = ancien.clone();
    assert_eq!(nouveau, ancien);
    let k: KnownCellAncien = KnownCell { cell: 7, bit: 1 };
    assert_eq!((k.cell, k.bit), (7, 1));
}
