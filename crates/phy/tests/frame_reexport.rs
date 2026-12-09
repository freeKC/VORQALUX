//! Étape MIG-2 (`docs/product/SDK_ARCHITECTURE.md` § 17) : les contrats d'image vivent dans
//! `vq-frame` et `vq-phy` les réexporte sous `vq_phy::frame`. Ce test vérifie à la compilation
//! que chaque élément public atteint par l'ancien chemin est le MÊME élément que celui de
//! `vq-frame` (identité de type, pas une copie) : une fonction identité ne compile que si les
//! deux chemins désignent le même type.

use vq_phy::frame as ancien;

macro_rules! meme_type {
    ($($nom:ident),* $(,)?) => {
        $(
            #[allow(non_snake_case, dead_code)]
            fn $nom(x: vq_frame::$nom) -> ancien::$nom {
                x
            }
        )*
    };
}

meme_type!(
    SourceKind,
    SampleRange,
    CodecKind,
    TimestampOrigin,
    FrameTimestamp,
    CropRect,
    FrameMeta,
    GeometryError,
    FrameError,
    FrameRate,
    Size,
    Capabilities,
    CaptureConfig,
    ActualConfig,
    OwnedFrame,
    FakeSource,
    ReplayConfig,
    ReplaySource,
);

#[allow(dead_code)]
fn bail<'a>(x: vq_frame::FrameLease<'a>) -> ancien::FrameLease<'a> {
    x
}

#[allow(dead_code)]
fn source(x: &mut dyn vq_frame::FrameSource) -> &mut dyn ancien::FrameSource {
    x
}

#[test]
fn reexport_designe_les_types_de_vq_frame() {
    // Une valeur construite par un chemin s'emploie telle quelle par l'autre.
    let r: ancien::FrameRate = vq_frame::FrameRate::new(30, 1).expect("cadence valide");
    assert_eq!((r.num(), r.den()), (30, 1));
    assert_eq!(
        std::any::TypeId::of::<vq_frame::FrameMeta>(),
        std::any::TypeId::of::<ancien::FrameMeta>()
    );
}
