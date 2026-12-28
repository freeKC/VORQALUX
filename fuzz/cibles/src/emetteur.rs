//! Entrées valides, tirées de l'émetteur réel (`vq-sched`, `vq-ff1`, `vq-p0`) : contenus préparés,
//! symboles, charges de blocs, images d'états. Tout est déterministe et gardé d'un appel à l'autre.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use vq_content::MemorySource;
use vq_ff1::packet::{build_payload, payload_len, BlockHeader, BlockKind, SYMBOL_LEN};
use vq_ff1::{Ff1CodeSet, Ff1Format, Ff1Geometry, Ff1Header, Ff1Program, Ff1Renderer};
use vq_phy::profile::{Lane, TILE_COUNT};
use vq_phy::{FrameState, Modulator};
use vq_sched::{FastConfig, Ff1StateProducer, TxConfig, TxSession};
use vq_wire::{ManifestV1, PacketV1};

use crate::lecture::Alea;

/// Nombre de contenus de [`contenu`].
pub const CONTENUS: usize = 4;

/// Nom et octets du contenu `i` : un lien, un fichier de quelques symboles, un fichier vide, un
/// fichier de deux chunks (preuve de Merkle non vide, K = 1025).
pub fn source(i: usize) -> (&'static str, Vec<u8>) {
    match i % CONTENUS {
        0 => ("partage.txt", b"https://example.com/page?q=1\n".to_vec()),
        1 => ("photo d'été.jpg", Alea::new(0xF11E).octets(5_000)),
        2 => ("vide.bin", Vec::new()),
        _ => ("deux.bin", Alea::new(0x2C).octets(262_144 + 3_000)),
    }
}

/// Session d'émission neuve du contenu `i`.
pub fn session(i: usize) -> TxSession {
    let (nom, octets) = source(i);
    TxSession::from_source(
        nom,
        Box::new(MemorySource::new(octets)),
        &TxConfig::default(),
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .expect("session d'émission")
}

/// Contenu prêt à émettre.
pub struct Contenu {
    tx: RefCell<TxSession>,
    /// Manifeste.
    pub manifeste: ManifestV1,
    /// Ses 256 octets.
    pub octets: [u8; 256],
    /// Son étiquette.
    pub tag: [u8; 8],
}

impl Contenu {
    /// Symbole `esi` du chunk `bloc` (ramené dans le fichier).
    pub fn symbole(&self, bloc: u32, esi: u32) -> [u8; 256] {
        let mut s = [[0u8; 256]; 1];
        self.tx
            .borrow_mut()
            .symbols_into(bloc % self.manifeste.chunk_count, esi & 0x00ff_ffff, &mut s)
            .expect("symbole");
        s[0]
    }

    /// Charge d'un bloc FF1 du code `code` : `manifeste` dit si la case 0 porte le manifeste.
    pub fn charge(&self, code: u8, bloc: u32, esi: u32, manifeste: bool) -> Vec<u8> {
        let m = Ff1CodeSet::Decided
            .symbols_per_block(code & 3)
            .expect("code décidé");
        let h = BlockHeader {
            kind: if manifeste {
                BlockKind::ManifestAndData
            } else {
                BlockKind::Data
            },
            first_esi: esi & 0x00ff_ff00,
            chunk: bloc % self.manifeste.chunk_count,
        };
        let symboles: Vec<[u8; SYMBOL_LEN]> = (0..h.data_symbols(m) as u32)
            .map(|k| self.symbole(h.chunk, h.first_esi + k))
            .collect();
        let mut out = vec![0u8; payload_len(m)];
        let mf = manifeste.then_some(&self.octets);
        build_payload(&h, mf, &symboles, m, &mut out).expect("charge");
        out
    }

    /// Bandeau d'un état de ce contenu au code `code`, sur le petit écran des cibles.
    pub fn bandeau(&self, code: u8, compteur: u32) -> Ff1Header {
        Ff1Header {
            format: format_simple(code),
            flags: 0,
            counter: compteur,
            tag: self.tag,
        }
    }
}

/// Contenu `i` (modulo [`CONTENUS`]), préparé une fois par fil.
pub fn contenu(i: usize) -> Rc<Contenu> {
    thread_local! {
        static T: RefCell<[Option<Rc<Contenu>>; CONTENUS]> = const { RefCell::new([None, None, None, None]) };
    }
    let i = i % CONTENUS;
    T.with(|t| {
        Rc::clone(t.borrow_mut()[i].get_or_insert_with(|| {
            let tx = session(i);
            Rc::new(Contenu {
                manifeste: tx.manifest().clone(),
                octets: *tx.manifest_bytes(),
                tag: tx.manifest().tag(),
                tx: RefCell::new(tx),
            })
        }))
    })
}

// ------------------------------------------------------------------------------------------ FF1

/// Écran d'une session à un type : le plus petit format usuel qui porte un bloc.
pub const ECRAN_SIMPLE: (u16, u16, u8) = (640, 360, 6);
/// Écran d'une session à types mêlés.
pub const ECRAN_MELE: (u16, u16, u8) = (960, 540, 6);
/// Programme de la session à types mêlés.
pub const PROGRAMME: &str = "c2:3x10,c3:0x6";

/// Format d'un état à un type.
pub fn format_simple(code: u8) -> Ff1Format {
    let (width, height, module) = ECRAN_SIMPLE;
    Ff1Format {
        width,
        height,
        module,
        cell_px: 2,
        code: code & 3,
    }
}

/// Suite d'images d'états d'une session FF1 réelle.
pub struct Film {
    /// Largeur et hauteur.
    pub taille: (usize, usize),
    /// Une géométrie par type.
    pub geos: Vec<Arc<Ff1Geometry>>,
    /// Drapeaux et étiquette.
    pub entete: Ff1Header,
    /// Compteur et image de chaque état.
    pub etats: Vec<(u32, Vec<u8>)>,
}

/// Nombre de films de [`film`].
pub const FILMS: usize = 4;
/// États par film.
pub const ETATS: usize = 6;

/// Film `i` : lien en code 3, petit fichier en code 0, petit fichier à types mêlés, lien en code 1
/// au voisinage du rebouclage du compteur.
pub fn film(i: usize) -> Rc<Film> {
    thread_local! {
        static T: RefCell<[Option<Rc<Film>>; FILMS]> = const { RefCell::new([None, None, None, None]) };
    }
    let i = i % FILMS;
    T.with(|t| Rc::clone(t.borrow_mut()[i].get_or_insert_with(|| Rc::new(tourne(i)))))
}

fn tourne(i: usize) -> Film {
    let (quoi, code, compteur) = [
        (0, 3, 1_000),
        (1, 0, 70_000),
        (1, 0, 5),
        (0, 1, u32::MAX - 2),
    ][i];
    let tx = session(quoi);
    let mele = i == 2;
    let config = FastConfig::default();
    let (mut producteur, geos, drapeaux) = if mele {
        let p = Ff1Program::parse(PROGRAMME, Ff1CodeSet::Decided).expect("programme");
        let (l, h, m) = ECRAN_MELE;
        let geos: Vec<_> = p
            .formats(l, h, m)
            .into_iter()
            .map(|f| Arc::new(Ff1Geometry::new(f).expect("géométrie")))
            .collect();
        let drapeaux = p.flags();
        let prod = Ff1StateProducer::with_program(tx, &p, l, h, m, config, compteur);
        (prod.expect("producteur"), geos, drapeaux)
    } else {
        let f = format_simple(code);
        let prod = Ff1StateProducer::new(tx, f, Ff1CodeSet::Decided, config, compteur);
        let geo = Arc::new(Ff1Geometry::new(f).expect("géométrie"));
        (prod.expect("producteur"), vec![geo], 0)
    };
    let mut rendu =
        Ff1Renderer::new_typed(geos.clone(), drapeaux, producteur.tag()).expect("rendu");
    let etats = (0..ETATS)
        .map(|_| {
            let e = producteur.next_state().expect("état");
            let img = rendu.render_typed(e.kind, e.counter, &e.payload_refs());
            (e.counter, img.expect("image").to_vec())
        })
        .collect();
    let f = geos[0].format;
    Film {
        taille: (usize::from(f.width), usize::from(f.height)),
        entete: Ff1Header {
            format: f,
            flags: drapeaux,
            counter: compteur,
            tag: producteur.tag(),
        },
        geos,
        etats,
    }
}

// ------------------------------------------------------------------------------------------- P0

/// Écran P0 : le canvas à l'échelle 2.
pub const ECRAN_P0: (u32, u32) = (832, 448);

/// Image d'écran P0 d'un état donné.
pub fn image_p0(etat: &FrameState) -> Vec<u8> {
    let (l, h) = ECRAN_P0;
    let mut m = Modulator::new();
    m.render(etat);
    let place = Modulator::layout(l, h).expect("écran assez grand");
    let mut img = vec![0u8; place.gray_len().expect("taille")];
    m.write_gray(&place, &mut img).expect("rendu P0");
    img
}

/// État P0 du contenu `i` : les huit fragments du manifeste, puis ceux des huit premiers symboles,
/// un par voie de chaque tuile. Un petit contenu y tient en entier.
pub fn etat_p0(i: usize) -> FrameState {
    let c = contenu(i);
    let mut e = FrameState::default();
    for n in 0..4 * TILE_COUNT {
        let (rang, f) = (n / 8, n % 8);
        let (o, fragment) = (32 * f, f as u8);
        let p = if rang == 0 {
            PacketV1::manifest(c.tag, fragment, c.octets[o..o + 32].try_into().expect("32"))
        } else {
            let esi = rang as u32 - 1;
            let s = c.symbole(0, esi);
            PacketV1::data(
                c.tag,
                0,
                esi,
                fragment,
                s[o..o + 32].try_into().expect("32"),
            )
        };
        let mot = p.expect("paquet").to_wire();
        e.set(n / 4, Lane::ALL[n % 4], Some(mot));
    }
    e
}
