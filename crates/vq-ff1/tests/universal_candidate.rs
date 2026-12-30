//! Profil universel CANDIDAT (ADR 0023, lot 2) : en-tête commun, types, règle d'émission et codage d'un
//! état, sous les identifiants d'essai `0xF2` et `0xC0`. TEST, sans optique.
//!
//! Sources des valeurs attendues, aucune ne venant du moteur : la section 16.9 de la spécification, et
//! `vectors/universal_candidate.txt`, produit par
//! `research/reports/data/profil_universel/vecteurs_n5.py`.

use vq_ff1::geometry::FormatError;
use vq_ff1::header::message_bits;
use vq_ff1::packet::{build_payload, BlockHeader, BlockKind, BlockView, PacketError, SYMBOL_LEN};
use vq_ff1::universal::header::{CRITICAL_FLAGS, IGNORABLE_FLAGS};
use vq_ff1::universal::table::{ShareRow, Slot, UniversalRow, MIN_UNIVERSAL_STATES};
use vq_ff1::universal::{
    codec_seed, pilot_levels_into, render_state, stream_key, RuleError, RuleTable, UpGeometry,
    UpHeader, UpHeaderError, UpType, CANDIDATE, GEN, HEADER_VERSION, PRM, PROFILE, REVISION, SCR,
};
use vq_ff1::{BannerError, Ff1Format, Ff1Header, RenderError, STREAM_PAD, STREAM_PILOT};
use vq_softfec::block::scramble_key;
use vq_softfec::prng::SplitMix;
use vq_softfec::BlockScratch;

const VECTORS: &str = include_str!("vectors/universal_candidate.txt");
const TAG: [u8; 8] = [0x3c, 0xae, 0x81, 0xac, 0x4a, 0xa0, 0x05, 0x39];

/// ADR 0023 § 7.4, grandes trames, « les deux admises » : la ligne `c8:0` disparaît.
const LARGE_C6: RuleTable = RuleTable {
    universal: &[
        UniversalRow {
            kind: UpType::C6_0,
            min_blocks: 2,
        },
        UniversalRow {
            kind: UpType::C4_0,
            min_blocks: 2,
        },
    ],
    ..CANDIDATE
};
/// ADR 0023 § 7.4, trames moyennes, « les deux admises » : `c6:0` y demande trois blocs.
const MEDIUM_C4: RuleTable = RuleTable {
    universal: &[
        UniversalRow {
            kind: UpType::C8_0,
            min_blocks: 3,
        },
        UniversalRow {
            kind: UpType::C6_0,
            min_blocks: 3,
        },
        UniversalRow {
            kind: UpType::C4_0,
            min_blocks: 2,
        },
    ],
    ..CANDIDATE
};
const TABLES: [(&str, RuleTable); 3] = [
    ("candidat", CANDIDATE),
    ("grandes-c6", LARGE_C6),
    ("moyennes-c4", MEDIUM_C4),
];

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn to_bits(word: &[u8]) -> Vec<bool> {
    word.iter()
        .flat_map(|o| (0..8).rev().map(move |b| (o >> b) & 1 == 1))
        .collect()
}

fn to_octets(bits: &[bool]) -> Vec<u8> {
    bits.chunks(8)
        .map(|b| b.iter().fold(0, |a, &x| (a << 1) | u8::from(x)))
        .collect()
}

/// Lignes du fichier de vecteurs commençant par `kind`, en champs, sans le commentaire final.
fn vectors(kind: &str) -> Vec<Vec<&'static str>> {
    VECTORS
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let l = l.split(" # ").next().unwrap();
            l.split(' ').collect::<Vec<_>>()
        })
        .filter(|f| f[0] == kind)
        .collect()
}

fn header(frame: (u16, u16, u8), kind: UpType, counter: u32) -> UpHeader {
    UpHeader::new(frame, kind, counter, TAG).unwrap()
}

// ---------------------------------------------------------------------------------------------------
// Section 16.9 de la spécification
// ---------------------------------------------------------------------------------------------------

/// En-têtes de la section 16.9 : le moteur donne les mêmes 20 octets, aux octets 0 et 1 près ; avec les
/// deux valeurs proposées à leur place, son codage donne le CRC32C et la parité du texte.
#[test]
fn spec_16_9_headers_are_found_but_for_the_two_trial_octets() {
    let large = (3200, 2000, 20);
    let cases = [
        (
            header(large, UpType::C8_0, 0),
            "03011063f9f3d392000000003cae81ac4aa00539",
            "1d23cc38",
            "aaa5622af411fac1",
        ),
        (
            header(large, UpType::C2_3, 1),
            "03011063f9f3d301000000013cae81ac4aa00539",
            "a3c4a584",
            "a2183d46b8a10f50",
        ),
        (
            header((1280, 720, 8), UpType::C4_0, 2),
            "03011027f8b3c791000000023cae81ac4aa00539",
            "07ec5817",
            "084cbfb3df58153d",
        ),
    ];
    for (h, message, crc, parity) in cases {
        let mut m = h.to_message();
        assert_eq!((m[0], m[1]), (HEADER_VERSION, PROFILE));
        (m[0], m[1]) = (0x03, 0x01);
        assert_eq!(m.to_vec(), unhex(message));
        let want = unhex(&format!("{message}{crc}{parity}"));
        assert_eq!(to_octets(&message_bits(&m)), want);
        // Valeurs non attribuées : ni émises, ni lues (UP-15).
        assert_eq!(
            UpHeader::decode_bits(&to_bits(&want)),
            Err(UpHeaderError::Version(0x03))
        );
    }
}

/// Constantes, générateur, brouillage et permutation de la section 16.9. Aucun ne dépend des octets
/// provisoires.
#[test]
fn spec_16_9_generator_and_permutation_values_are_found() {
    assert_eq!(GEN, 0x5550_3031_4745_4E31);
    assert_eq!(SCR, 0x5550_3031_5343_5231);
    assert_eq!(PRM, 0x5550_3031_5052_4D31);
    assert_eq!(stream_key(&TAG, 0, STREAM_PILOT), 0x9852_15f3_19f2_10d7);
    assert_eq!(stream_key(&TAG, 0, STREAM_PAD), 0xb351_61ef_efab_3111);
    let text = |b: &[u8]| b.iter().map(|x| x.to_string()).collect::<String>();
    let mut pilots = [0u8; 16];
    pilot_levels_into(&TAG, 0, &mut pilots);
    assert_eq!(text(&pilots), "0001011011101110");
    let g = UpGeometry::new((3200, 2000, 20), UpType::C8_0).unwrap();
    assert_eq!(text(&g.padding_bits(&TAG, 0)[..16]), "1000100000011101");
    assert_eq!(vq_ff1::scramble_seed(&TAG, 0, 0), 0xd6bc_b8df_629a_a3eb);
    assert_eq!(scramble_key(codec_seed(&TAG, 0, 0)), 0x8297_9e89_ae9d_db73);
    assert_eq!(g.capacity().data_cells, 68_900);
    assert_eq!(g.perm()[..4], [4512, 6948, 51110, 65750]);
    let g = UpGeometry::new((1280, 720, 8), UpType::C4_0).unwrap();
    assert_eq!(g.capacity().data_cells, 38_605);
    assert_eq!(g.perm()[..4], [26537, 10460, 33150, 17983]);
}

// ---------------------------------------------------------------------------------------------------
// Vecteurs N5 : ce qui se lit, ce qui se refuse
// ---------------------------------------------------------------------------------------------------

/// En-têtes à lire : champs retrouvés, réécriture à l'identique (mot de 32 octets compris), quatre octets
/// faux corrigés. Un récepteur FF1 les tient tous pour étrangers.
#[test]
fn n5_readable_headers_roundtrip_and_stay_foreign_to_ff1() {
    let all = vectors("lu");
    assert_eq!(all.len(), 19);
    for v in all {
        let word = unhex(v[1]);
        let mut bits = to_bits(&word);
        let h = UpHeader::decode_bits(&bits).unwrap_or_else(|e| panic!("{v:?} : {e}"));
        let n = |i: usize| v[i].parse::<u32>().unwrap();
        let f = h.format();
        assert_eq!(
            [f.width, f.height, u16::from(f.module)].map(u32::from),
            [n(2), n(3), n(4)]
        );
        assert_eq!(u32::from(h.kind().number()), n(5));
        assert_eq!((h.revision().into(), h.flags().into()), (n(6), n(7)));
        assert_eq!((h.counter(), h.tag().to_vec()), (n(8), unhex(v[9])));
        assert_eq!(to_octets(&h.bits()), word, "{v:?}");
        for octet in [0usize, 9, 20, 31] {
            bits[octet * 8 + 2] ^= true;
        }
        assert_eq!(UpHeader::decode_bits(&bits), Ok(h));
        assert_eq!(
            Ff1Header::decode_bits(&bits),
            Err(BannerError::Foreign(HEADER_VERSION))
        );
    }
}

/// En-têtes à refuser, avec leur raison. Le récepteur FF1 n'en lit aucun non plus.
#[test]
fn n5_refused_headers_give_the_expected_reason() {
    let all = vectors("refus");
    assert_eq!(all.len(), 58);
    for v in all {
        let bits = to_bits(&unhex(v[2]));
        let e = UpHeader::decode_bits(&bits).expect_err(v[2]);
        let reason = match e {
            UpHeaderError::Unreadable => "illisible",
            UpHeaderError::Version(_) => "version",
            UpHeaderError::Profile(_) => "profil",
            UpHeaderError::Revision(_) => "revision",
            UpHeaderError::CriticalFlags(_) => "critique",
            UpHeaderError::Type { .. } => "type",
            UpHeaderError::UniversalBit(_) => "role",
            UpHeaderError::Format(_) => "format",
        };
        assert_eq!(reason, v[1], "{v:?} : {e}");
        assert!(Ff1Header::decode_bits(&bits).is_err(), "{v:?}");
    }
}

/// Balayage complet des octets 0, 1, 2 et 7 : seules les valeurs prévues se lisent.
#[test]
fn every_value_of_the_identifying_octets_is_sorted() {
    let base = header((3200, 2000, 20), UpType::C8_0, 7).to_message();
    let read = |octet: usize| -> Vec<u8> {
        (0..=255u8)
            .filter(|&v| {
                let mut m = base;
                m[octet] = v;
                UpHeader::from_message(&m).is_ok()
            })
            .collect()
    };
    assert_eq!(read(0), [HEADER_VERSION]);
    assert_eq!(read(1), [PROFILE]);
    // Révisions 1 à 14, chacune avec les quatre combinaisons des drapeaux ignorables.
    let octet2: Vec<u8> = (1..=14u8)
        .flat_map(|r| (0..4u8).map(move |x| (r << 4) | x))
        .collect();
    assert_eq!(read(2), octet2);
    assert_eq!(read(7), [0x01, 0x02, 0x03, 0x90, 0x91, 0x92]);
    assert_eq!(CRITICAL_FLAGS | IGNORABLE_FLAGS, 0x0F);
    assert_eq!(CRITICAL_FLAGS & IGNORABLE_FLAGS, 0);
}

/// Un vrai bandeau FF1 n'est pas lu comme un en-tête du candidat.
#[test]
fn ff1_banners_are_not_candidate_headers() {
    let h = Ff1Header {
        format: Ff1Format::default_for(3200, 2000),
        flags: 0,
        counter: 3,
        tag: TAG,
    };
    assert_eq!(
        UpHeader::decode_bits(&h.bits()),
        Err(UpHeaderError::Version(0xF1))
    );
}

/// Flux à états inconnus : ils sont ignorés un par un, les autres états restent dans la même session. Un
/// drapeau ignorable ne coupe pas la session ; tout champ de la clé la sépare.
#[test]
fn unknown_states_do_not_break_the_session() {
    let frame = (3200, 2000, 20);
    let plan = CANDIDATE.plan(3200, 2000).unwrap();
    let key = header(frame, UpType::C8_0, 0).session_key();
    let mut kept = 0;
    for c in 0..64u32 {
        let mut m = header(frame, plan.kind_at(c), c).to_message();
        let refused = match c % 8 {
            1 => {
                m[7] = 0x04; // type rapide d'une révision future
                true
            }
            3 => {
                m[2] |= 0b1000; // drapeau critique inconnu
                true
            }
            5 => {
                m[2] |= 0b0010; // drapeau ignorable inconnu
                false
            }
            _ => false,
        };
        match UpHeader::from_message(&m) {
            Ok(h) => {
                assert!(!refused);
                assert_eq!(h.session_key(), key, "état {c}");
                kept += 1;
            }
            Err(_) => assert!(refused, "état {c}"),
        }
    }
    assert_eq!(kept, 48);
    let mut m = header(frame, UpType::C8_0, 0).to_message();
    m[2] = 0x20;
    let others = [
        UpHeader::from_message(&m).unwrap(),
        header((3200, 2000, 19), UpType::C8_0, 0),
        header((3199, 2000, 20), UpType::C8_0, 0),
        header((3200, 1999, 20), UpType::C8_0, 0),
        UpHeader::new(frame, UpType::C8_0, 0, *b"AUTRE-ET").unwrap(),
    ];
    for o in others {
        assert_ne!(o.session_key(), key);
    }
}

/// Aller-retour sur des réglages tirés, et refus à la construction de tout ce qu'OP-1 refuse.
#[test]
fn drawn_headers_roundtrip_and_invalid_ones_cannot_be_built() {
    let mut rng = SplitMix::new(0x5055);
    let (mut good, mut bad) = (0, 0);
    for _ in 0..4000 {
        let frame = (
            rng.below(8400) as u16,
            rng.below(8400) as u16,
            rng.below(70) as u8,
        );
        let kind = UpType::ALL[rng.below(UpType::ALL.len())];
        let counter = rng.next_u64() as u32;
        let valid = kind.kind().format(frame.0, frame.1, frame.2).validate();
        match UpHeader::new(frame, kind, counter, rng.next_u64().to_be_bytes()) {
            Ok(h) => {
                assert!(valid.is_ok());
                assert_eq!(UpHeader::decode_bits(&h.bits()), Ok(h));
                good += 1;
            }
            Err(e) => {
                assert_eq!(e, UpHeaderError::Format(valid.unwrap_err()));
                bad += 1;
            }
        }
    }
    assert!(good > 500 && bad > 500, "{good} {bad}");
    assert_eq!(
        UpHeader::new((0, 2000, 20), UpType::C8_0, 0, TAG),
        Err(UpHeaderError::Format(FormatError::ScreenOutOfRange {
            width: 0,
            height: 2000
        }))
    );
}

// ---------------------------------------------------------------------------------------------------
// Règle d'émission (§ 16.5) : une table, et rien d'autre
// ---------------------------------------------------------------------------------------------------

/// Trames des vecteurs, sous la règle du candidat et sous les deux issues de l'ADR 0023 (§ 7.4) qui la
/// changent : seule la TABLE diffère d'un cas à l'autre.
#[test]
fn rule_follows_its_table_and_nothing_else() {
    let all = vectors("trame");
    assert_eq!(all.len(), 3 * 31);
    for v in all {
        let table = TABLES.iter().find(|t| t.0 == v[1]).unwrap().1;
        assert_eq!(table.check(), Ok(()));
        let (w, h) = (v[2].parse().unwrap(), v[3].parse().unwrap());
        let got = table.plan(w, h).map(|p| {
            [
                usize::from(p.module),
                usize::from(p.universal.kind().cell_px),
                p.capacity.blocks,
                p.capacity.data_symbols,
                p.universal_states(),
            ]
        });
        let want = (v[4] != "hors").then(|| [4, 5, 6, 7, 8].map(|i| v[i].parse().unwrap()));
        assert_eq!(got, want, "{v:?}");
        let Some(p) = table.plan(w, h) else { continue };
        // UP-11, à la plus basse cadence prévue par les programmes recommandés.
        assert!(p.holds_floor(17.5), "{v:?}");
        // En-tête, types et clé : les mêmes fonctions servent les trois tables.
        let key = header((w, h, p.module), p.universal, 0).session_key();
        for c in 0..16 {
            let kind = p.kind_at(c);
            let x = header((w, h, p.module), kind, c);
            assert_eq!(x.session_key(), key);
            assert_eq!(kind.is_universal(), kind == p.universal);
            assert_eq!(x.to_message()[7] >> 7 == 1, kind == p.universal);
        }
    }
}

/// Les issues du § 7.4 ne changent que la famille de trames visée.
#[test]
fn planned_changes_touch_only_their_family_of_frames() {
    let kind = |t: &RuleTable, w, h| t.plan(w, h).unwrap().universal;
    // Grandes : c8:0 devient c6:0. Moyennes à deux blocs : c6:0 devient c4:0.
    assert_eq!(kind(&CANDIDATE, 3200, 2000), UpType::C8_0);
    assert_eq!(kind(&LARGE_C6, 3200, 2000), UpType::C6_0);
    assert_eq!(kind(&CANDIDATE, 1920, 1080), UpType::C6_0);
    assert_eq!(kind(&MEDIUM_C4, 1920, 1080), UpType::C4_0);
    let mut seen = [0usize; 2];
    for w in (1208..=5120u16).step_by(8) {
        let h = (u32::from(w) * 9).div_ceil(16) as u16;
        let p = CANDIDATE.plan(w, h).unwrap_or_else(|| panic!("{w} × {h}"));
        assert!(p.holds_floor(17.5));
        if p.universal != UpType::C8_0 {
            assert_eq!(LARGE_C6.plan(w, h), Some(p));
            seen[0] += 1;
        }
        if p.universal != UpType::C6_0 || p.capacity.blocks > 2 {
            assert_eq!(MEDIUM_C4.plan(w, h), Some(p));
            seen[1] += 1;
        }
    }
    assert!(seen[0] > 100 && seen[1] > 100, "{seen:?}");
}

/// Programmes recommandés : textes de la section 16.5, restes modulo 4, rebouclage du compteur.
#[test]
fn recommended_programs_match_the_specification_text() {
    let text = |s: &ShareRow| {
        let t: Vec<String> = s.order.iter().map(|x| format!("{x:?}")).collect();
        t.join(" ")
    };
    let rows: Vec<(usize, usize, String)> = CANDIDATE
        .shares
        .iter()
        .map(|s| (s.min_blocks, s.universal_states(), text(s)))
        .collect();
    let want = [
        (4, 4, "U U B C C A U B A C A U B A C A"),
        (3, 6, "U B U C U A B U C A U B A U C A"),
        (2, 9, "U U B U C U U A U B U C U A U A"),
    ];
    assert_eq!(rows, want.map(|(b, k, t)| (b, k, t.to_string())));
    let p = CANDIDATE.plan(1280, 720).unwrap();
    assert_eq!(p.kind_at(u32::MAX), p.kind_at(15));
    assert_eq!(p.kind_at(0), UpType::C4_0);
    assert_eq!(p.kind_at(2), UpType::C2_2);
}

/// Une table modifiée de travers est refusée par le contrôle.
#[test]
fn inconsistent_tables_are_reported() {
    use Slot::{A, U};
    const fn row(kind: UpType, min_blocks: usize) -> UniversalRow {
        UniversalRow { kind, min_blocks }
    }
    const FAST_IN_LIST: &[UniversalRow] = &[row(UpType::C2_3, 2)];
    const NO_PROGRAM: &[UniversalRow] = &[row(UpType::C8_0, 1)];
    const THREE: &[ShareRow] = &[ShareRow {
        min_blocks: 2,
        order: [U, U, U, A, A, A, A, A, A, A, A, A, A, A, A, A],
    }];
    const SAME_RESIDUE: &[ShareRow] = &[ShareRow {
        min_blocks: 2,
        order: [U, A, A, A, U, A, A, A, U, A, A, A, U, A, A, A],
    }];
    let with = |universal, shares| RuleTable {
        universal,
        shares,
        ..CANDIDATE
    };
    let (u, s) = (CANDIDATE.universal, CANDIDATE.shares);
    assert_eq!(with(&[], s).check(), Err(RuleError::Empty));
    assert_eq!(
        with(FAST_IN_LIST, s).check(),
        Err(RuleError::Role(UpType::C2_3))
    );
    assert_eq!(with(NO_PROGRAM, s).check(), Err(RuleError::Order(1)));
    assert_eq!(with(u, THREE).check(), Err(RuleError::Share(3)));
    assert_eq!(with(u, SAME_RESIDUE).check(), Err(RuleError::Residue(0)));
    let mut t = CANDIDATE;
    t.fast[1] = UpType::C4_0;
    assert_eq!(t.check(), Err(RuleError::Role(UpType::C4_0)));
    assert_eq!(MIN_UNIVERSAL_STATES, 4);
}

// ---------------------------------------------------------------------------------------------------
// Codage et image d'un état
// ---------------------------------------------------------------------------------------------------

/// Charges d'un état : bloc 0 avec manifeste, les autres de données ; le bloc `odd`, s'il existe, prend une
/// sorte de bloc inconnue.
fn payloads(g: &UpGeometry, seed: u64, odd: Option<usize>) -> Vec<Vec<u8>> {
    let cap = g.capacity();
    let mut rng = SplitMix::new(seed);
    let mut symbol = || {
        let mut s = [0u8; SYMBOL_LEN];
        s.iter_mut().for_each(|o| *o = rng.next_u64() as u8);
        s
    };
    (0..cap.blocks)
        .map(|j| {
            let kind = [BlockKind::ManifestAndData, BlockKind::Data][j.min(1)];
            let h = BlockHeader {
                kind,
                first_esi: 1000 * j as u32,
                chunk: 3,
            };
            let manifest = (j == 0).then(&mut symbol);
            let m = cap.symbols_per_block;
            let data: Vec<_> = (0..h.data_symbols(m)).map(|_| symbol()).collect();
            let mut p = vec![0; g.payload_len()];
            build_payload(&h, manifest.as_ref(), &data, m, &mut p).unwrap();
            if odd == Some(j) {
                p[0] = 3;
            }
            p
        })
        .collect()
}

fn refs(p: &[Vec<u8>]) -> Vec<&[u8]> {
    p.iter().map(Vec::as_slice).collect()
}

/// Lecture d'une image parfaite, écrite d'après le texte : en-têtes, pilotes, bourrage, blocs.
fn read_back(img: &[u8], frame: (u16, u16, u8), kind: UpType) -> (UpHeader, Vec<Vec<u8>>) {
    let g = UpGeometry::new(frame, kind).unwrap();
    let (l, grid, cap) = (g.layout(), g.grid(), g.capacity());
    let at = |(x, y): (f64, f64)| img[y as usize * l.width as usize + x as usize] == 255;
    let heads = [0, 1].map(|band| {
        let bits: Vec<bool> = (0..256)
            .map(|i| at(l.header_cell_center(band, i % 64, i / 64)))
            .collect();
        UpHeader::decode_bits(&bits).unwrap()
    });
    assert_eq!(heads[0], heads[1]);
    let h = heads[0];
    let mut pilots = vec![0; cap.pilots];
    pilot_levels_into(&h.tag(), h.counter(), &mut pilots);
    for (i, &want) in pilots.iter().enumerate() {
        let (cx, cy) = grid.pilot_cell(i as u32);
        assert_eq!(at(grid.cell_center(cx, cy)), want == 1, "pilote {i}");
    }
    let cells: Vec<bool> = grid
        .data_cell_positions()
        .into_iter()
        .map(|(cx, cy)| at(grid.cell_center(cx, cy)))
        .collect();
    let stream: Vec<bool> = g.perm().iter().map(|&c| cells[c as usize]).collect();
    let (coded, padding) = stream.split_at(cap.blocks * cap.n);
    let want = g.padding_bits(&h.tag(), h.counter());
    assert!(padding.iter().zip(&want).all(|(&a, &b)| a == (b == 1)));
    let mut scratch = BlockScratch::for_codec(g.codec());
    let blocks = coded
        .chunks(cap.n)
        .enumerate()
        .map(|(j, c)| {
            let llr: Vec<i8> = c.iter().map(|&b| if b { -40 } else { 40 }).collect();
            let seed = codec_seed(&h.tag(), h.counter(), j as u16);
            // Avec la graine de FF1, le bloc est perdu : les deux profils ne se mélangent pas.
            let ff1 = vq_ff1::scramble_seed(&h.tag(), h.counter(), j as u16);
            assert!(g.codec().decode(&llr, ff1, &mut scratch).is_err());
            g.codec().decode(&llr, seed, &mut scratch).unwrap()
        })
        .collect();
    (h, blocks)
}

/// Chaque type fait l'aller-retour image → charges, sur la trame où la règle l'emploie.
#[test]
fn every_type_roundtrips_through_the_image_of_a_state() {
    let cases = [
        ((3200, 2000, 20), UpType::C8_0, 0),
        ((1920, 1080, 11), UpType::C6_0, u32::MAX),
        ((1280, 720, 8), UpType::C4_0, 2),
        ((1280, 720, 8), UpType::C2_3, 3),
        ((1280, 720, 8), UpType::C2_2, 4),
        ((1280, 720, 8), UpType::C4_3, 5),
    ];
    for (frame, kind, counter) in cases {
        let h = header(frame, kind, counter);
        let g = UpGeometry::new(frame, kind).unwrap();
        let sent = payloads(&g, u64::from(counter) + 1, None);
        let img = render_state(&h, &refs(&sent)).unwrap();
        let (got, blocks) = read_back(&img, frame, kind);
        assert_eq!((got, &blocks), (h, &sent), "{kind}");
    }
}

/// Une sorte de bloc inconnue est refusée seule : les autres blocs de l'état se lisent (TR-8, § 16.7).
#[test]
fn an_unknown_block_kind_is_ignored_alone() {
    let (frame, kind) = ((3200, 2000, 20), UpType::C8_0);
    let g = UpGeometry::new(frame, kind).unwrap();
    let sent = payloads(&g, 9, Some(1));
    let img = render_state(&header(frame, kind, 6), &refs(&sent)).unwrap();
    let (_, blocks) = read_back(&img, frame, kind);
    let m = g.capacity().symbols_per_block;
    let kinds: Vec<_> = blocks
        .iter()
        .map(|b| BlockView::parse(b, m).map(|v| v.header.kind))
        .collect();
    assert_eq!(
        kinds,
        [
            Ok(BlockKind::ManifestAndData),
            Err(PacketError::Kind(3)),
            Ok(BlockKind::Data)
        ]
    );
}

/// Hors des bandeaux et de la grille, l'image est celle de FF1 (mêmes marqueurs, rampes et règles) ; dans
/// ces deux zones, elle diffère.
#[test]
fn fixed_elements_are_those_of_ff1() {
    let (frame, kind) = ((1280, 720, 8), UpType::C4_0);
    let g = UpGeometry::new(frame, kind).unwrap();
    let sent = payloads(&g, 5, None);
    let up = render_state(&header(frame, kind, 77), &refs(&sent)).unwrap();
    let ff1 = Ff1Header {
        format: kind.kind().format(frame.0, frame.1, frame.2),
        flags: 0,
        counter: 77,
        tag: TAG,
    };
    let ff1 = vq_ff1::render_state(&ff1, &refs(&sent)).unwrap();
    let l = g.layout();
    let mut diff = [0usize; 2];
    for (i, (a, b)) in up.iter().zip(&ff1).enumerate() {
        let (x, y) = (i as u32 % l.width, i as u32 / l.width);
        let inside = |r: &vq_ff1::layout::Rect| x >= r.x0 && x < r.x1 && y >= r.y0 && y < r.y1;
        let zone = if l.header.iter().any(inside) {
            0
        } else if inside(&l.data) {
            1
        } else {
            assert_eq!(a, b, "pixel ({x}, {y})");
            continue;
        };
        diff[zone] += usize::from(a != b);
    }
    assert!(diff[0] > 0 && diff[1] > 10_000, "{diff:?}");
}

/// Un en-tête reçu avec un drapeau ou une autre révision ne se réémet pas (UP-2) ; charges contrôlées.
#[test]
fn only_plain_headers_are_rendered() {
    let (frame, kind) = ((1280, 720, 8), UpType::C4_0);
    let g = UpGeometry::new(frame, kind).unwrap();
    let sent = payloads(&g, 5, None);
    let h = header(frame, kind, 1);
    assert_eq!((h.revision(), h.flags()), (REVISION, 0));
    for octet in [0x11u8, 0x12, 0x20] {
        let mut m = h.to_message();
        m[2] = octet;
        let other = UpHeader::from_message(&m).unwrap();
        assert_eq!(
            render_state(&other, &refs(&sent)),
            Err(RenderError::Session)
        );
    }
    assert!(matches!(
        render_state(&h, &refs(&sent[1..])),
        Err(RenderError::BlockCount { .. })
    ));
    let short = [&sent[0][..], &sent[1][1..]];
    assert!(matches!(
        render_state(&h, &short),
        Err(RenderError::Payload { block: 1, .. })
    ));
}
