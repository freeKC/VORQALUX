//! Graines des cibles : des entrées valides, engendrées à partir de l'émetteur réel, d'où l'outil
//! de fuzzing part. Tout est déterministe : `cargo run --bin graines -- DOSSIER` refait les mêmes
//! fichiers, octet pour octet.

use vq_content::d1::build_fixed;
use vq_ff1::header::message_bits;
use vq_ff1::universal::{UpHeader, UpType};
use vq_ff1::{Ff1Header, FLAG_MIRE};
use vq_phy::profile::Lane;
use vq_wire::{BulkV2, E3Packet};

use crate::emetteur::{contenu, film, session, source, PROGRAMME};
use crate::lecture::Alea;

/// Graines de la cible `nom` : nom de fichier et octets. Vide pour une cible inconnue.
pub fn graines(nom: &str) -> Vec<(String, Vec<u8>)> {
    let v: Vec<Vec<u8>> = match nom {
        "reed_solomon" => reed_solomon(),
        "paquet_v1" => paquet_v1(),
        "paquet_v2" => paquet_v2(),
        "paquet_e3" => paquet_e3(),
        "manifeste" => manifeste(),
        "nom_fichier" => {
            let mut v = textes(NOMS);
            // Nom de périphérique que seule la troncature découvre.
            v.push(format!("nul{}x.txt", " ".repeat(130)).into_bytes());
            v
        }
        "merkle" => (0..6)
            .flat_map(|k| [0u8, 1].map(|i| vec![i, k, 1, 0, 9, 0x10, 0, 0, 0, 1]))
            .collect(),
        "catalogue_d1" => [(0, 4096), (1, 300), (2, 300), (3, 65_536)]
            .map(|(i, n)| {
                build_fixed(&source(i).1[..], n, None)
                    .expect("catalogue")
                    .to_bytes()
            })
            .to_vec(),
        "contenu_livre" => contenu_livre(),
        "bandeau_ff1" => bandeau_ff1(),
        "bloc_ff1" => bloc_ff1(),
        "programme_ff1" => textes(&[
            PROGRAMME,
            "c2:3x4,c2:2x3,c4:3x4,c6:0x5",
            "c2:3x17,c3:0x7,c4:1x5,c8:0x3",
            "c2:3x10,c3:3x3,c4:3x1,c8:3x1,c12:3x1",
            "c2:6x64",
            " c2:0x16 ",
        ]),
        "bloc_ldpc" => bloc_ldpc(),
        "fontaine" => fontaine(),
        "recepteur_v1" => recepteur_v1(),
        "ingestion_ff1" => ingestion_ff1(),
        "reprise_session" => reprise_session(),
        "image_ff1" => image_ff1(),
        "image_brute" => image_brute(),
        "image_p0" => image_p0(),
        "geometrie_image" => geometrie_image(),
        "mjpeg" => mjpeg(),
        "config_json" => config_json(),
        "interface_c" => interface_c(),
        "jeu_de_captures" => jeu_de_captures(),
        "etat_emetteur" => etat_emetteur(),
        _ => Vec::new(),
    };
    v.into_iter()
        .enumerate()
        .map(|(i, o)| (format!("graine-{i:02}"), o))
        .collect()
}

/// Morceaux mis bout à bout.
fn joint(morceaux: &[&[u8]]) -> Vec<u8> {
    morceaux.concat()
}

fn textes(t: &[&str]) -> Vec<Vec<u8>> {
    t.iter().map(|s| s.as_bytes().to_vec()).collect()
}

const NOMS: &[&str] = &[
    "photo d'été.jpg",
    "../../etc/passwd",
    "C:\\Windows\\System32\\a.dll",
    "CON.txt",
    "facture\u{202e}fdp.exe",
    "...",
    " nom avec espaces . ",
    "a.tar.gz",
    "com¹.log",
    "un nom de fichier volontairement très long, plus long que les cent vingt-huit octets du \
     manifeste, pour atteindre la troncature.extension",
];

fn reed_solomon() -> Vec<Vec<u8>> {
    [
        (32u8, 24u8),
        (96, 60),
        (192, 144),
        (255, 1),
        (2, 1),
        (10, 10),
    ]
    .iter()
    .map(|&(n, k)| {
        let message = Alea::new(u64::from(n)).octets(usize::from(k));
        // Deux effacements, deux fautes, puis un mot quelconque.
        joint(&[
            &[n, k],
            &message,
            &[2, 1, 5, 2, 0, 7, 0x11, 0x22, 0x33, 0x44, 0xff],
        ])
    })
    .collect()
}

fn paquet_v1() -> Vec<Vec<u8>> {
    let mut tx = session(1);
    let mut v = Vec::new();
    for voie in Lane::ALL {
        let p = tx.next_packet(voie).expect("paquet");
        v.push(p.to_message().to_vec());
        v.push(joint(&[&[0], &p.to_wire()]));
        v.push(joint(&[&[0], &p.to_message(), &[1, 3, 4, 40, 90, 1, 2, 3]]));
    }
    v
}

fn paquet_v2() -> Vec<Vec<u8>> {
    let c = contenu(1);
    let paquets = [
        BulkV2::manifest(c.tag, c.octets),
        BulkV2::data(c.tag, 0, 3, c.symbole(0, 3)).expect("paquet"),
        BulkV2::idle(c.tag),
    ];
    paquets
        .iter()
        .flat_map(|p| {
            [
                p.to_message().to_vec(),
                joint(&[&[0], &p.to_wire()]),
                joint(&[&[0], &p.to_message(), &[1, 2, 7, 90, 1, 2, 2, 8, 91, 3, 4]]),
            ]
        })
        .collect()
}

fn paquet_e3() -> Vec<Vec<u8>> {
    let c = contenu(3);
    [0u64, 1, 2, 20]
        .iter()
        .map(|&equation_id| {
            let p = E3Packet {
                manifest_id: c.manifeste.id(),
                equation_id,
                payload: c.symbole(0, 0),
            };
            // Nombre de chunks et K du paquet qui suit.
            joint(&[&p.to_bytes(), &[1, 0, 0, 1, 44, 0, 0, 4, 1]])
        })
        .collect()
}

fn manifeste() -> Vec<Vec<u8>> {
    let mut v: Vec<Vec<u8>> = (0..4).map(|i| contenu(i).octets.to_vec()).collect();
    let (sha, racine) = ([1u8; 32], [2u8; 32]);
    for (taille, nom) in [(5_000u64, "photo.jpg"), (1 << 40, "très gros.bin"), (0, "")] {
        let t = taille.to_be_bytes();
        v.push(joint(&[&t, &[0], &sha, &racine, nom.as_bytes()]));
    }
    v
}

fn contenu_livre() -> Vec<Vec<u8>> {
    let corps: &[&[u8]] = &[
        b"https://example.com/page?q=1#ici\n",
        b"HTTP://Example.COM:8080/",
        b"http://192.0.2.7/x",
        b"https://[2001:db8::1]:443/",
        b"http://banque.example@autre.example/",
        "Bonjour,\r\n\tun texte accentué\u{202e} et caché\u{200b}.".as_bytes(),
        b"\xEF\xBB\xBFhttps://example.com/",
        b"\xff\xfe\x00",
        b"",
    ];
    let mut v: Vec<Vec<u8>> = corps.iter().map(|c| joint(&[&[0], c])).collect();
    v.push(joint(&[&[2], corps[0]]));
    v
}

/// Mot de 32 octets d'un bandeau.
fn mot(message: &[u8; 20]) -> Vec<u8> {
    message_bits(message)
        .chunks(8)
        .map(|b| b.iter().fold(0, |a, &x| a << 1 | u8::from(x)))
        .collect()
}

fn bandeau_ff1() -> Vec<Vec<u8>> {
    let mut entetes: Vec<Ff1Header> = (0..4).map(|i| film(i).entete).collect();
    entetes.push(Ff1Header {
        flags: FLAG_MIRE,
        tag: [0; 8],
        ..entetes[0]
    });
    // En-têtes du profil universel candidat (ADR 0023) : un par type.
    let candidats = UpType::ALL.into_iter().map(|t| {
        UpHeader::new((3200, 2000, 20), t, 7, *b"CANDIDAT")
            .expect("en-tête")
            .to_message()
    });
    entetes
        .iter()
        .map(Ff1Header::to_message)
        .chain(candidats)
        .flat_map(|m| [mot(&m), joint(&[&m, &[1, 2, 4, 3, 9, 1]])])
        .collect()
}

fn bloc_ff1() -> Vec<Vec<u8>> {
    let c = contenu(1);
    let mut v: Vec<Vec<u8>> = (0..4u8)
        .map(|code| joint(&[&[code], &c.charge(code, 0, 0, code % 2 == 0)]))
        .collect();
    // Bourrage, et manifeste seul de fin d'émission.
    v.push(vec![0, 2]);
    v.push(joint(&[
        &[3, 1, 0, 0, 0, 0xff, 0xff, 0xff, 0xff],
        &c.octets,
    ]));
    v
}

fn bloc_ldpc() -> Vec<Vec<u8>> {
    (0..4u8)
        .flat_map(|id| {
            let graine = u64::from(id).to_be_bytes();
            let charge = Alea::new(7).octets(64);
            [
                joint(&[
                    &[id],
                    &graine,
                    &[0],
                    &charge,
                    &[3, 0, 1, 90, 1, 1, 200, 9, 9, 0],
                ]),
                joint(&[&[id], &graine, &[1], &charge]),
            ]
        })
        .collect()
}

fn fontaine() -> Vec<Vec<u8>> {
    let tete = |n: u16| joint(&[&n.to_be_bytes(), &9u64.to_be_bytes()]);
    vec![
        // Bloc de 2 048 octets (K = 8) : huit sources, décodage.
        joint(&[&tete(511), &[0, 0, 0, 7, 7]]),
        // Cinq sources, quatre réparations, décodage.
        joint(&[&tete(511), &[0, 0, 0, 4, 0, 1, 0, 0, 1, 0, 3, 7]]),
        // Un symbole altéré, retiré, remplacé.
        joint(&[
            &tete(511),
            &[
                4, 0, 0, 0, 2, 1, 1, 0, 3, 0xff, 0, 0, 0, 7, 7, 6, 0, 0, 0, 2, 0, 0, 2, 0, 7,
            ],
        ]),
        // Bloc de 4 octets.
        joint(&[&tete(0), &[0, 0, 0, 0, 7]]),
    ]
}

fn recepteur_v1() -> Vec<Vec<u8>> {
    // Limites, contenu, puis opérations (voir `cible_recepteur_v1`).
    let manifeste = [1, 15];
    let accord = [9];
    // Suite de `n` symboles entiers depuis l'ESI `esi`, sans altération.
    let suite = |bloc: u8, esi: u8, n: u8| [4, bloc, 0, esi, n - 1, 0xff];
    // La même, en symboles de réparation (ESI ≥ 1024).
    let repare = |bloc: u8, n: u8| [4, bloc, 1, 0, 4, 1, 0, n - 1, 0xff];
    let publie = [11];
    vec![
        // Lien, fichier vide, petit fichier : complets.
        joint(&[&[0, 0], &manifeste, &accord, &suite(0, 0, 3), &publie]),
        joint(&[&[0, 2], &manifeste, &accord, &publie]),
        joint(&[&[0, 1], &manifeste, &accord, &suite(0, 0, 21), &publie]),
        // Symboles reçus avant le manifeste, puis réparations seules.
        joint(&[&[0, 1], &repare(0, 24), &manifeste, &accord, &publie]),
        // Fragments : deux symboles à trous, petites capacités.
        joint(&[
            &[1, 1],
            &manifeste,
            &accord,
            &[
                2,
                0,
                0,
                1,
                0b1010_1010,
                0,
                2,
                0,
                0,
                2,
                0xff,
                0,
                2,
                0,
                0,
                1,
                0b0101_0101,
                0,
            ],
            &suite(0, 0, 21),
            &publie,
        ]),
        // Symbole altéré en route, puis la bonne version et des réparations.
        joint(&[
            &[0x40, 1],
            &manifeste,
            &accord,
            &[4, 0, 0, 0, 20, 3, 1, 0, 5, 0x80],
            &suite(0, 0, 24),
            &repare(0, 30),
            &publie,
        ]),
        // Deux chunks ; manifeste forgé ; mot V1 et paquet V2.
        joint(&[&[0, 3], &manifeste, &accord, &suite(1, 0, 13), &publie]),
        joint(&[
            &[0, 1],
            &[8, 1, 1, 0, 3, 0x40, 1],
            &accord,
            &suite(0, 0, 21),
            &publie,
        ]),
        joint(&[&[0, 1], &[6, 1], &contenu(1).symbole(0, 0)[..32], &[0; 9]]),
        joint(&[&[0, 1], &manifeste, &accord, &[7, 0, 0, 0, 1], &[0; 60]]),
    ]
}

fn ingestion_ff1() -> Vec<Vec<u8>> {
    // Code, opération, puis ses paramètres (voir `cible_ingestion_ff1`).
    let suite = |code: u8, debut: u8, n: u8| [code, 1, 0, debut, n - 1];
    let accord = |code: u8| [code, 8, 5, 0];
    let publie = [0, 9];
    vec![
        // Lien : manifeste et symboles dans un seul bloc.
        joint(&[&[0, 0], &suite(3, 0, 1), &accord(3), &publie]),
        joint(&[&[0, 2], &suite(0, 0, 1), &accord(0), &publie]),
        // Petit fichier en réparations, codes 0 et 3.
        joint(&[
            &[0, 1],
            &suite(3, 4, 4),
            &accord(3),
            &suite(3, 9, 4),
            &publie,
        ]),
        joint(&[
            &[0x10, 1],
            &accord(0),
            &suite(0, 4, 4),
            &accord(0),
            &suite(0, 9, 4),
            &suite(0, 14, 4),
            &publie,
        ]),
        // Bloc altéré, bandeau quelconque, charge brute.
        joint(&[
            &[0, 1],
            &[3, 3, 0, 0, 0, 0, 0, 1, 1, 2, 0, 1, 1, 0, 2, 3],
            &accord(3),
            &publie,
        ]),
        joint(&[&[0, 1], &[0, 5, 0, 0, 0, 1, 7, 1, 1, 0, 0, 1, 0], &publie]),
        joint(&[&[0, 1], &[0, 6, 0, 200], &[1; 200], &publie]),
        // Manifeste forgé : racine fausse.
        joint(&[
            &[0, 0],
            &[0, 7, 1, 1, 0, 40, 9, 1],
            &accord(0),
            &suite(0, 0, 1),
            &publie,
        ]),
    ]
}

fn reprise_session() -> Vec<Vec<u8>> {
    let mut v = Vec::new();
    for magasin in 0..5u8 {
        // Intact, avec et sans relecture des chunks prouvés.
        v.push(vec![magasin, 0, 0]);
        v.push(vec![magasin, 0, 0x40]);
        // Un octet changé dans chacun des premiers fichiers, CRC rendu juste.
        for fichier in 0..4 {
            v.push(vec![magasin, 1, fichier, 0, 0, 0, 0, 60, 1, 0, 5, 1, 1, 0]);
        }
        // Troncature, ajout, entrée de journal forgée, fichier retiré, session forgée.
        v.push(vec![magasin, 1, 0, 3, 0, 0, 0, 100, 0]);
        v.push(vec![
            magasin, 1, 0, 4, 0, 10, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 0,
        ]);
        v.push(vec![magasin, 1, 0, 5, 1, 0, 1, 7, 7, 7]);
        v.push(vec![magasin, 1, 1, 6, 0]);
        v.push(vec![magasin, 1, 0, 7, 0, 0, 0, 0, 0, 0, 0x20, 0, 0, 1]);
    }
    v
}

/// Une image de `image_ff1` : état `etat`, retouches `ops` (leur nombre en tête), sans anomalie de
/// dimensions ni d'horodatage.
fn vue(etat: u8, ops: &[u8]) -> Vec<u8> {
    joint(&[&[0, 0, etat, 0], ops, &[3, 3, 0, 1, 0]])
}

fn image_ff1() -> Vec<Vec<u8>> {
    let film_de = |choix: u8, film: u8, vues: &[Vec<u8>]| {
        joint(&[&[choix, 0, film, vues.len() as u8 - 1], &vues.concat()])
    };
    let intacte = |e: u8| vue(e, &[0]);
    let mut v = Vec::new();
    for f in 0..4 {
        v.push(film_de(
            f & 1,
            f,
            &[intacte(0), intacte(1), intacte(2), intacte(3)],
        ));
    }
    // Bandeaux : compteur changé, octets changés, vingt octets bruts.
    v.push(film_de(
        0,
        0,
        &[intacte(0), vue(1, &[1, 0, 1, 0, 0, 9, 9, 2]), intacte(2)],
    ));
    v.push(film_de(
        0,
        1,
        &[vue(0, &[1, 0, 2, 1, 0, 7, 0x10, 0]), intacte(1)],
    ));
    let mut brut = vec![1, 0, 0];
    brut.extend_from_slice(&film(1).entete.to_message());
    brut.push(2);
    v.push(film_de(0, 0, &[intacte(0), vue(1, &brut), intacte(2)]));
    // Image à cheval, aplat, translation, contraste.
    v.push(film_de(
        0,
        0,
        &[intacte(0), vue(1, &[1, 1, 1, 128, 2]), intacte(2)],
    ));
    let aplat = [1, 2, 0, 60, 60, 80, 80, 0, 200, 0, 0, 0, 0, 0, 0, 0, 1];
    v.push(film_de(1, 1, &[intacte(0), vue(1, &aplat), intacte(2)]));
    v.push(film_de(
        1,
        0,
        &[vue(0, &[1, 2, 160, 3, 254]), vue(1, &[1, 2, 120, 100, 80])],
    ));
    // État forgé.
    let forge = [
        &[0u8, 7, 0, 0, 3, 0xE9, 0, 0, 20][..],
        &[1; 20],
        &[0, 0, 3, 3, 0, 1, 0],
    ]
    .concat();
    v.push(film_de(0, 0, &[intacte(0), forge]));
    v
}

fn image_brute() -> Vec<Vec<u8>> {
    // Écran FF1 réel réduit à 64 colonnes, dégradé, damier.
    let f = film(0);
    let (w, h) = f.taille;
    let reduit: Vec<u8> = (0..64 * 36)
        .map(|i| f.etats[0].1[(i / 64) * (h / 36) * w + (i % 64) * (w / 64)])
        .collect();
    let degrade: Vec<u8> = (0..64 * 16).map(|i| (i % 64 * 4) as u8).collect();
    let damier: Vec<u8> = (0..32 * 32)
        .map(|i| if (i / 32 + i) % 2 == 0 { 0 } else { 255 })
        .collect();
    vec![
        joint(&[&[63, 5], &reduit]),
        joint(&[&[63, 3], &degrade]),
        joint(&[&[31, 7], &damier]),
        vec![0, 0, 9],
    ]
}

fn image_p0() -> Vec<Vec<u8>> {
    vec![
        vec![0, 0, 0, 0, 0],
        vec![1, 0, 0, 0, 0],
        vec![2, 0, 0, 0, 0],
        // Mot forgé, aplat, translation, métadonnées changées.
        vec![1, 1, 3, 1, 2, 0, 5, 9, 0, 6, 7, 1, 0, 0, 0],
        vec![
            0, 0, 1, 0, 100, 100, 50, 50, 0, 255, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0,
        ],
        vec![0, 0, 1, 160, 2, 1, 0, 0],
        vec![
            0, 0, 0, 1, 1, 5, 1, 7, 0, 0, 0, 10, 0, 0, 0, 0, 10, 0, 0, 0, 1, 0, 0,
        ],
    ]
}

fn geometrie_image() -> Vec<Vec<u8>> {
    let tete = |w: u8, h: u8| joint(&[&[w, h], &[0; 8]]);
    let plan = Alea::new(3).octets(1_500);
    vec![
        // Plan compact, pas de ligne plus long, 16 bits, recadrage.
        joint(&[&tete(40, 30), &[0, 6, 0], &[0; 8], &plan]),
        joint(&[&tete(40, 30), &[0, 2, 0, 0, 0, 48, 0], &[0; 8], &plan]),
        joint(&[
            &tete(20, 15),
            &[2, 4, 10, 3, 0, 0, 0, 2, 0, 2, 0, 0, 0, 44, 0],
            &[0; 8],
            &plan,
        ]),
        joint(&[
            &tete(40, 30),
            &[
                0, 7, 0, 0, 0, 4, 0, 0, 0, 0, 4, 0, 0, 0, 0, 8, 0, 0, 0, 0, 8, 0,
            ],
            &[0; 8],
            &plan,
        ]),
    ]
}

/// Image JPEG grise de `w` × `h` (multiples de 8), un niveau par bloc, sans tables de Huffman ni
/// marque de fin si `fin` est faux : ce que livrent beaucoup de webcams.
fn jpeg(w: usize, h: usize, fin: bool) -> Vec<u8> {
    // Codes de la table K.3 (catégories 0 à 8), et « fin de bloc » de la table K.5.
    const DC: [(u32, u32); 9] = [
        (0, 2),
        (2, 3),
        (3, 3),
        (4, 3),
        (5, 3),
        (6, 3),
        (14, 4),
        (30, 5),
        (62, 6),
    ];
    let mut o = vec![0xff, 0xd8, 0xff, 0xdb, 0, 67, 0];
    o.extend_from_slice(&[8; 64]);
    o.extend_from_slice(&[0xff, 0xc0, 0, 11, 8, 0, h as u8, 0, w as u8, 1, 1, 0x11, 0]);
    o.extend_from_slice(&[0xff, 0xda, 0, 8, 1, 1, 0, 0, 63, 0]);
    let (mut acc, mut n, mut avant) = (0u32, 0u32, 0i32);
    let mut ecrit = |o: &mut Vec<u8>, v: u32, bits: u32| {
        acc = acc << bits | v;
        n += bits;
        while n >= 8 {
            let b = (acc >> (n - 8)) as u8;
            o.push(b);
            if b == 0xff {
                o.push(0);
            }
            n -= 8;
            acc &= (1 << n) - 1;
        }
    };
    for i in 0..(w / 8) * (h / 8) {
        // Coefficient continu du bloc : son niveau moyen, moins 128, au pas de 8.
        let dc = (i as i32 * 37) % 200 - 100;
        let d = dc - avant;
        avant = dc;
        let cat = 32 - d.unsigned_abs().leading_zeros();
        let (code, longueur) = DC[cat as usize];
        ecrit(&mut o, code, longueur);
        let v = if d < 0 { d + (1 << cat) - 1 } else { d };
        ecrit(&mut o, v as u32, cat);
        ecrit(&mut o, 0b1010, 4);
    }
    ecrit(&mut o, 0x7f, 7);
    if fin {
        o.extend_from_slice(&[0xff, 0xd9]);
    }
    o
}

fn mjpeg() -> Vec<Vec<u8>> {
    [(1u8, 1u8, true), (15, 7, true), (3, 3, false)]
        .iter()
        .map(|&(a, b, fin)| {
            let (w, h) = (8 * (1 + usize::from(a)), 8 * (1 + usize::from(b)));
            joint(&[&[a, b], &jpeg(w, h, fin)])
        })
        .collect()
}

fn config_json() -> Vec<Vec<u8>> {
    let textes: &[(u8, &str)] = &[
        (
            0,
            r#"{"max_file_size_bytes":1000,"decode_threads":1,"demod_threads":4,"backlog_frames":8}"#,
        ),
        (
            1,
            r#"{"front_threads":2,"ldpc_threads":3,"input_queue":6,"accept":"first","tag":"0011223344556677"}"#,
        ),
        (
            1,
            r#"{"pin_front":[0,1],"pin_mode":"set","ruler_purity":0.95,"standby_exempt":[0],"resume":"manual"}"#,
        ),
        (
            2,
            r#"{"front_threads":1,"input_queue":6,"info":{"label":"grand angle","width":960,"height":720}}"#,
        ),
        (
            3,
            r#"{"front_threads":2,"neighbor_eq":true,"max_pipeline_threads":16}"#,
        ),
        (3, r#"{"accept":"first"}"#),
        (3, "{}"),
        (1, ""),
    ];
    textes
        .iter()
        .map(|(g, t)| joint(&[&[*g], t.as_bytes()]))
        .collect()
}

fn interface_c() -> Vec<Vec<u8>> {
    let mut configuration = vec![1, 0, 0, 0];
    configuration.extend_from_slice(&(1u64 << 30).to_be_bytes());
    configuration.extend_from_slice(&[0; 40]);
    configuration.push(0);
    configuration.extend_from_slice(br#"{"front_threads":2}"#);
    // Genre, capacité sur deux octets, puis nom et contenu.
    vec![
        joint(&[&[0, 1, 0, 11], b"partage.txthttps://example.com/"]),
        joint(&[&[0, 0, 5, 8], "note.txtun texte accentué".as_bytes()]),
        configuration,
        joint(&[
            &[2, 0, 0],
            &[0, 0, 0, 0, 0, 0, 0, 8, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 8],
            &[0; 32],
        ]),
        // ABI 3.4 : genre, capacité, choix (source, appareil, image), puis JSON ou métadonnées.
        joint(&[
            &[3, 0, 0, 0, 1],
            &[0, 0, 0, 2, 0, 0, 0, 2, 0, 0, 0, 1],
        ]),
        joint(&[
            &[3, 0, 0, 1],
            br#"{"thermal_status":1,"thermal_headroom":0.4,"battery_current_ua":-420000,"charging":true,"plugged":2}"#,
        ]),
        joint(&[&[3, 0, 0, 2, 1, 0, 0, 0, 7], &[0; 24]]),
    ]
}

fn jeu_de_captures() -> Vec<Vec<u8>> {
    let lignes = concat!(
        r#"{"index":0,"sensor_timestamp_ns":1000,"exposure_ns":2000000,"iso":100,"luma_offset":0}"#,
        "\n\n",
        r#"{"index":1,"sensor_timestamp_ns":null,"focus_distance":1.5,"luma_offset":64,"dropped_before":2}"#,
        "\r\npas du json\n",
        r#"{"index":18446744073709551615}"#
    );
    let meta = r#"{"format":"vqlab-capture-1","width":1280,"height":720,"frame_count":2}"#;
    vec![
        joint(&[&[0, 63], lignes.as_bytes()]),
        joint(&[&[0, 63], meta.as_bytes()]),
        vec![0, 0],
    ]
}

fn etat_emetteur() -> Vec<Vec<u8>> {
    // Pour chacun des trois émetteurs : état intact, un octet changé, état tronqué.
    (0..3u8)
        .flat_map(|i| {
            [
                vec![i, 2, 0],
                vec![i, 2, 1, 0, 60, 1],
                vec![i, 2, 2, 0, 45, 1, 0, 90, 0x80],
                vec![i, 1, 0, 0, 0, 20],
            ]
        })
        .collect()
}
