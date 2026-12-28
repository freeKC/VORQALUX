//! Continuité d'une émission FF1 à travers les changements de taille de la surface d'émission
//! (fenêtre de l'application redimensionnée), règle `vorqalux_tx::runtime::surface::fit_surface`.
//!
//! L'application, à chaque nouvelle taille de sa zone cliente, ajuste la trame (`fit_surface`,
//! ici le profil des séances : programme `c2:3x4,c2:2x3,c4:3x4,c8:0x5`, tenue 6, M = 20), ouvre une
//! NOUVELLE session d'émission sur le même fichier (même manifeste, même étiquette) et un nouveau
//! producteur dont le compteur initial CONTINUE celui du précédent. Ce test reproduit exactement
//! cette émission (`open_session` puis `source_for`, rendu luma `FastSource::next_into`) et la
//! fait lire par les deux récepteurs du dépôt, sans rien y changer :
//!
//! (a) récepteur hors ligne `Ff1Receiver` puis récepteur persistant `Ff1Ingest` / `Receiver` ;
//! (b) session temps réel `vorqalux_rx::runtime::fast::FastSession` (celle de l'APK et de
//!     `vq-webcam-rx`), image par image, chaque image attendue jusqu'à son traitement par le front.
//!
//! SIMULATION « image écran directe, fond noir » : la caméra est une image FIXE de 2000 × 1160
//! (fond 0) au centre de laquelle chaque trame est copiée pixel pour pixel (échelle 1, sans flou,
//! sans bruit, sans perspective). UNE image caméra par état (20 images/s pour 120 Hz et une tenue
//! de 6) : chaque état est montré une fois. Aucun canal optique n'est validé ici, seulement la
//! chaîne logicielle face au changement de géométrie.
//!
//! Tests :
//! 1. `trois_tailles_1080_720_540` : 1920 × 1080 (M = 10, programme complet) pendant
//!    [`N1_TROIS`] états, 1280 × 720 (M = 7, programme réduit `c2:3x4,c2:2x3,c4:3x9`) pendant
//!    [`N2_TROIS`] états, puis 960 × 540 (M = 6, même programme réduit) jusqu'à la
//!    reconstruction par les deux récepteurs (borne : [`MAX_IMAGES`]).
//! 2. `deux_tailles_1080_720` : 1920 × 1080 pendant [`N1_DEUX`] états puis 1280 × 720 jusqu'à la
//!    fin.
//! 3. `plus_petites_trames_lisibles_en_image_directe` : 640 × 360 (M = 6, programme réduit
//!    `c2:3x4,c2:2x12`) et 518 × 291 (M = 6, type unique de repli `c2:1` : c'est ce que rend la
//!    règle, pas le programme réduit), au moins un état décodé entièrement par le récepteur hors
//!    ligne.
//!
//! Pour chaque changement de taille et chaque récepteur : indice de la première image de la
//! nouvelle taille, indice de la première image dont un bandeau est lu (images perdues entre les
//! deux : réamorçage), changement de session et nouvelle époque signalés (a), états abandonnés,
//! chunks vérifiés, chunks partiels, symboles uniques stockés et octets temporaires relevés juste
//! avant et juste après (jamais en baisse), sessions de réception créées (une seule). Preuve de
//! conservation : les symboles uniques acquis après le dernier changement sont moins nombreux que
//! les `chunks × K` symboles distincts qu'exige le décodage (K unique du manifeste) ; le fichier
//! n'a donc pu être reconstruit qu'avec des symboles acquis AVANT ce changement.
//!
//! CONSTAT (TEST, comportement des récepteurs, rien n'y est changé) : les deux récepteurs suivent
//! le changement, mais pas tout de suite. Le front `Ff1Front` garde la session et la géométrie de
//! l'ancienne taille tant qu'il voit les marqueurs ; les bandeaux de la nouvelle trame n'y sont pas
//! lus, et l'amorçage n'est relancé qu'après [`REBOOTSTRAP_AFTER`] = 8 images verrouillées sans
//! bandeau (`crates/fast/src/ff1/front.rs`, constante ligne 110, test `stale` lignes 1316 à 1335).
//! Les 8 premières images de chaque nouvelle taille sont donc perdues (ici 8 états, une image par
//! état ; 0,4 s à 20 images/s), à la 9ᵉ la nouvelle session est adoptée (`session_change`,
//! nouvelle époque). Corollaire relevé avec 8 états à 1280 × 720 : une taille tenue 8 images ou
//! moins n'est jamais lue, le réamorçage tombe sur la taille suivante.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use vorqalux_rx::ff1::{
    ff1_limits, Ff1Ingest, Ff1Receiver, Ff1ReceiverConfig, FrameInput, MAX_RX_WINDOW,
};
use vorqalux_rx::runtime::fast::{FastFrame, FastSession, FastSnapshot, FastSubmit};
use vorqalux_rx::Receiver;
use vorqalux_tx::ff1::{Ff1CodeSet, Ff1Program};
use vorqalux_tx::runtime::fast_offscreen::{open_session, source_for};
use vorqalux_tx::runtime::fast_prod::FastSource;
use vorqalux_tx::runtime::fast_settings::{FastSettings, DEFAULT_EPSILON};
use vorqalux_tx::runtime::surface::{fit_surface, SurfaceFit};
use vorqalux_tx::runtime::TxPlatform;
// Hors façade (dépendance de test, DEP-5) : seuil de réamorçage du front, cité par le constat.
use vq_fast::ff1::front::REBOOTSTRAP_AFTER;

/// Programme des séances G-C et I (profil par défaut de l'écran Envoyer jusqu'à la version 0.3.4).
const PROGRAMME: &str = "c2:3x4,c2:2x3,c4:3x4,c8:0x5";
/// Fréquence de l'écran simulé (Hz).
const HZ: f64 = 120.0;
/// Intervalle entre deux images caméra (ns) : une image par état, 120 Hz / tenue 6 = 20 états/s.
const PERIODE_NS: i64 = 50_000_000;
/// Image caméra fixe (fond noir), plus grande que toutes les trames.
const CAMERA: (usize, usize) = (2000, 1160);
/// Compteur initial de la première session d'émission.
const COMPTEUR_INITIAL: u32 = 0x1234_5678;
/// Images (donc états) au plus par scénario.
const MAX_IMAGES: u64 = 400;
/// Taille du fichier émis : deux chunks (256 Kio + 64 Kio).
const TAILLE_FICHIER: usize = 320 * 1024;
/// Trois tailles : états montrés à 1920 × 1080 avant le premier changement.
const N1_TROIS: u64 = 10;
/// Trois tailles : états montrés à 1280 × 720 avant le second changement (plus que
/// [`REBOOTSTRAP_AFTER`], sinon cette taille n'est jamais lue).
const N2_TROIS: u64 = 24;
/// Deux tailles : états montrés à 1920 × 1080 avant le changement.
const N1_DEUX: u64 = 18;

/// Réglages résolus du profil des séances, comme `fast_args::resolve` de l'application (le reste
/// aux défauts de l'ADR 0012) ; un seul fil de rendu.
fn profil_seances() -> FastSettings {
    let program = Ff1Program::parse(PROGRAMME, Ff1CodeSet::Decided).expect("programme");
    FastSettings {
        code: program.entries()[0].kind.code,
        codes: Ff1CodeSet::Decided,
        hold: 6,
        epsilon: DEFAULT_EPSILON,
        rho: 0.0,
        window: None,
        module: 20,
        cell: program.entries()[0].kind.cell_px,
        program: Some(program),
        single_type_program: None,
        max_states: None,
        max_seconds: None,
        looped: true,
        initial_counter: None,
        render_threads: 1,
        offscreen: None,
    }
}

/// Répertoire de travail sous CARGO_TARGET_TMPDIR, supprimé même si le test échoue.
struct Travail(PathBuf);

impl Travail {
    fn nouveau(nom: &str) -> Travail {
        let p = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("vq-surface-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).expect("répertoire de travail");
        Travail(p)
    }
}

impl Drop for Travail {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Fichier pseudo-aléatoire (xorshift) ; rend son SHA-256 en hexadécimal.
fn fichier_source(path: &Path, len: usize) -> String {
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    let data: Vec<u8> = (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect();
    std::fs::write(path, &data).expect("écriture de la source");
    hex(&Sha256::digest(&data))
}

/// Émission de l'application : une session et un producteur par taille de surface, compteur
/// continu d'une taille à l'autre.
struct Emetteur {
    fichier: PathBuf,
    demande: FastSettings,
    source: FastSource,
    fit: SurfaceFit,
    seq: u64,
    tampon: Vec<u8>,
    dernier_compteur: Option<u32>,
}

impl Emetteur {
    fn preparer(
        fichier: &Path,
        demande: &FastSettings,
        surface: (u32, u32),
        compteur: u32,
    ) -> (FastSource, SurfaceFit) {
        let fit = fit_surface(surface.0, surface.1, HZ, demande).expect("fit_surface");
        let mut s = fit.settings.clone();
        s.render_threads = 1;
        s.initial_counter = Some(compteur);
        let session = open_session(fichier).expect("session d'émission");
        let (src, _, _) = source_for(
            session,
            u32::from(fit.frame.0),
            u32::from(fit.frame.1),
            &s,
            TxPlatform::PORTABLE,
        )
        .expect("source FF1");
        (src, fit)
    }

    fn ouvrir(fichier: &Path, surface: (u32, u32)) -> Emetteur {
        let demande = profil_seances();
        let (source, fit) = Self::preparer(fichier, &demande, surface, COMPTEUR_INITIAL);
        println!(
            "  émission {} × {} : {}",
            surface.0,
            surface.1,
            fit.summary()
        );
        Emetteur {
            fichier: fichier.to_path_buf(),
            demande,
            source,
            fit,
            seq: 0,
            tampon: Vec::new(),
            dernier_compteur: None,
        }
    }

    /// Nouvelle taille : nouvelle session sur le même fichier, compteur continu.
    fn changer(&mut self, surface: (u32, u32)) {
        let suivant = self.source.producer.next_counter();
        let (source, fit) = Self::preparer(&self.fichier, &self.demande, surface, suivant);
        assert_eq!(source.info.manifest_id, self.source.info.manifest_id);
        assert_eq!(source.info.tag, self.source.info.tag);
        println!(
            "  émission {} × {} (compteur initial {suivant:#010x}) : {}",
            surface.0,
            surface.1,
            fit.summary()
        );
        self.source = source;
        self.fit = fit;
    }

    /// État suivant, copié au centre de l'image caméra (fond noir) ; rend son compteur.
    fn image_camera(&mut self, camera: &mut [u8]) -> u32 {
        let st = self
            .source
            .next_into(self.seq, std::mem::take(&mut self.tampon))
            .expect("état")
            .expect("émission continue");
        self.seq += 1;
        let (l, h) = (usize::from(self.fit.frame.0), usize::from(self.fit.frame.1));
        assert_eq!(st.luma.len(), l * h);
        let (x0, y0) = ((CAMERA.0 - l) / 2, (CAMERA.1 - h) / 2);
        camera.fill(0);
        for y in 0..h {
            camera[(y0 + y) * CAMERA.0 + x0..][..l].copy_from_slice(&st.luma[y * l..][..l]);
        }
        if let Some(c) = self.dernier_compteur {
            assert_eq!(st.counter, c.wrapping_add(1), "compteur discontinu");
        }
        self.dernier_compteur = Some(st.counter);
        self.tampon = st.luma;
        st.counter
    }
}

/// Relevé d'un récepteur après une image.
#[derive(Clone, Copy, Debug, Default)]
struct Releve {
    /// Au moins un bandeau lu dans l'image.
    bandeau: bool,
    /// Nouvelle session adoptée par le front (L, H, M) ; (a) seulement.
    session: Option<(u16, u16, u8)>,
    /// Nouvelle époque ouverte ; (a) seulement.
    epoque: bool,
    /// Amorçage relancé ; (a) seulement.
    reamorcage: bool,
    /// États abandonnés : par l'image (a), cumul relevé par le pipeline (b, relevé à 1 Hz).
    abandonnes: u64,
    /// États décodés (cumul).
    etats: u64,
    verifies: u32,
    partiels: u32,
    symboles: u64,
    disque: u64,
    sessions_rx: u64,
    complet: bool,
}

/// (a) Récepteur hors ligne puis récepteur persistant.
struct HorsLigne {
    rx: Ff1Receiver,
    ing: Ff1Ingest,
    chunks: u32,
    etats: u64,
}

impl HorsLigne {
    fn nouveau(dir: &Path, chunks: u32) -> HorsLigne {
        let r = Receiver::open(dir, ff1_limits(MAX_RX_WINDOW)).expect("récepteur");
        HorsLigne {
            rx: Ff1Receiver::new(Ff1ReceiverConfig::default()),
            ing: Ff1Ingest::new(r, Ff1CodeSet::Decided),
            chunks,
            etats: 0,
        }
    }

    fn image(&mut self, i: u64, luma: &[u8]) -> Releve {
        let step = self.rx.push_frame(&FrameInput {
            index: i,
            ts: Some(i as i64 * PERIODE_NS),
            dropped_before: 0,
            luma,
            width: CAMERA.0,
            height: CAMERA.1,
        });
        for st in &step.states {
            self.ing.ingest_state(st);
            self.etats += u64::from(st.report.decoded > 0);
        }
        let mut r = self.releve(i);
        r.bandeau = step.frame.headers.iter().any(Option::is_some);
        r.session = step
            .frame
            .session_change
            .map(|h| (h.format.width, h.format.height, h.format.module));
        r.epoque = step.report.new_epoch;
        r.reamorcage = step.frame.rebootstrap_attempt;
        r.abandonnes = step.report.abandoned_states as u64;
        r
    }

    fn releve(&mut self, i: u64) -> Releve {
        let r = self.ing.receiver_mut();
        r.set_time(i * 50);
        if let Some(m) = r.pending_manifest() {
            r.confirm(m.manifest_id).expect("accord");
        }
        r.run_until_idle().expect("décodage");
        let c = r.chunk_counts();
        Releve {
            etats: self.etats,
            verifies: c.verified,
            partiels: c.partial,
            symboles: r.counters().symbols_unique,
            disque: r.temp_disk_bytes(),
            sessions_rx: r.counters().sessions_created,
            complet: c.verified == self.chunks,
            ..Releve::default()
        }
    }

    /// Fin de flux (états encore ouverts) puis finalisation ; rend le SHA-256 relu sur disque.
    fn finir(&mut self, i: u64) -> Option<String> {
        if !self.releve(i).complet {
            for st in self.rx.flush() {
                self.ing.ingest_state(&st);
            }
            if !self.releve(i).complet {
                return None;
            }
        }
        let f = self
            .ing
            .receiver_mut()
            .finalize()
            .expect("finalisation (a)");
        let lu = std::fs::read(&f.path).expect("lecture du fichier reconstruit");
        assert_eq!(hex(&f.sha256), hex(&Sha256::digest(&lu)));
        Some(hex(&Sha256::digest(&lu)))
    }
}

/// (b) Session temps réel de la façade de réception.
struct TempsReel {
    s: FastSession,
    soumises: u64,
    avec_bandeau: u64,
}

/// Réglages de la session temps réel : consentement automatique, file large (chaque image est de
/// toute façon attendue), dégradation coupée.
const CONFIG_TEMPS_REEL: &str = r#"{"accept":"first","input_queue":4096,"degrade":false}"#;

/// Attend une condition sur l'instantané ; rend le dernier instantané (condition vraie, ou délai
/// `max` écoulé).
fn attendre(
    s: &FastSession,
    max: Duration,
    mut cond: impl FnMut(&FastSnapshot) -> bool,
) -> FastSnapshot {
    let t = Instant::now();
    loop {
        let v = s.snapshot().expect("instantané");
        if cond(&v) || t.elapsed() > max {
            return v;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

impl TempsReel {
    fn nouveau(dir: &Path) -> TempsReel {
        TempsReel {
            s: FastSession::create(dir, CONFIG_TEMPS_REEL).expect("session temps réel"),
            soumises: 0,
            avec_bandeau: 0,
        }
    }

    fn image(&mut self, i: u64, luma: &[u8]) -> Releve {
        let r = self.s.submit(&FastFrame {
            luma,
            width: CAMERA.0 as u32,
            height: CAMERA.1 as u32,
            row_stride: CAMERA.0 as u32,
            pixel_stride: 1,
            timestamp_ns: Some(i as i64 * PERIODE_NS),
            frame_number: Some(i),
            dropped_before: Some(0),
        });
        assert_eq!(r, FastSubmit::Accepted, "image {i}");
        self.soumises += 1;
        let n = self.soumises;
        let v = attendre(&self.s, Duration::from_secs(120), |v| {
            v.frames.processed >= n
        });
        assert!(
            v.frames.processed >= n,
            "(b) : image {i} non traitée en 120 s"
        );
        let bandeau = v.frames.with_banner > self.avec_bandeau;
        self.avec_bandeau = v.frames.with_banner;
        let mut r = Self::releve(&v);
        r.bandeau = bandeau;
        r
    }

    fn releve(v: &FastSnapshot) -> Releve {
        let (verifies, partiels, complet) = v.progress.as_ref().map_or((0, 0, false), |p| {
            (p.verified, p.partial, p.verified == p.chunk_count)
        });
        Releve {
            abandonnes: v.pipeline.counters.abandoned_epoch,
            etats: v.states.decoded,
            verifies,
            partiels,
            symboles: v.rx_counters.symbols_unique,
            disque: v.storage.temp_disk_bytes,
            sessions_rx: v.rx_counters.sessions_created,
            complet: complet || v.final_file.is_some(),
            ..Releve::default()
        }
    }

    /// Finalisation ; rend le statut, le SHA-256 du fichier final et l'instantané final.
    fn finir(&self) -> (String, Option<String>, Releve) {
        let fin = self.s.finalize().expect("finalisation (b)");
        let sha = fin.final_file.as_ref().map(|f| {
            let lu = std::fs::read(&f.path).expect("lecture du fichier final (b)");
            let relu = hex(&Sha256::digest(&lu));
            assert_eq!(f.sha256, relu);
            relu
        });
        println!(
            "  (b) fin : statut {} ({}), états décodés {}, abandonnés (époque) {}, avant \
             étalonnage {}, avant LDPC {}, images avec bandeau {} / {}",
            fin.status,
            fin.reason,
            fin.snapshot.states.decoded,
            fin.snapshot.pipeline.counters.abandoned_epoch,
            fin.snapshot.states.abandoned_before_calibration,
            fin.snapshot.states.abandoned_before_ldpc,
            fin.snapshot.frames.with_banner,
            fin.snapshot.frames.processed
        );
        (fin.status.clone(), sha, Self::releve(&fin.snapshot))
    }
}

/// Bilan d'un changement de taille pour un récepteur.
struct Changement {
    /// Première image de la nouvelle taille dont un bandeau est lu.
    relu: Option<u64>,
    /// Relevé de la dernière image de l'ancienne taille.
    avant: Releve,
}

/// Analyse les relevés d'un récepteur autour de chaque changement ; affiche et contrôle la
/// conservation (comptes jamais en baisse, une seule session de réception).
fn analyser(nom: &str, releves: &[Releve], changements: &[u64]) -> Vec<Changement> {
    let mut out = Vec::new();
    for &c in changements {
        let c = c as usize;
        if c == 0 || c >= releves.len() {
            continue;
        }
        let avant = releves[c - 1];
        let relu = (c..releves.len()).find(|&j| releves[j].bandeau);
        let apres = releves[relu.unwrap_or(releves.len() - 1)];
        println!(
            "  {nom} changement à l'image {c} : premier bandeau relu à {:?} ({} image(s) sans \
             bandeau) ; avant [vérifiés {}, partiels {}, symboles {}, disque {} o, états {}] ; \
             après [vérifiés {}, partiels {}, symboles {}, disque {} o, états {}]",
            relu,
            relu.map_or(releves.len() - c, |j| j - c),
            avant.verifies,
            avant.partiels,
            avant.symboles,
            avant.disque,
            avant.etats,
            apres.verifies,
            apres.partiels,
            apres.symboles,
            apres.disque,
            apres.etats
        );
        assert!(
            apres.verifies >= avant.verifies,
            "{nom} : chunks vérifiés perdus"
        );
        assert!(apres.symboles >= avant.symboles, "{nom} : symboles perdus");
        assert!(
            apres.verifies + apres.partiels >= avant.verifies + avant.partiels,
            "{nom} : chunks entamés perdus"
        );
        // CONSTAT (voir l'en-tête du module) : exactement REBOOTSTRAP_AFTER images sans bandeau
        // avant la relecture de la nouvelle taille.
        assert_eq!(
            relu.map(|j| (j - c) as u32),
            Some(REBOOTSTRAP_AFTER),
            "{nom} : images perdues au changement de l'image {c}"
        );
        out.push(Changement {
            relu: relu.map(|j| j as u64),
            avant,
        });
    }
    for w in releves.windows(2) {
        assert!(w[1].symboles >= w[0].symboles && w[1].verifies >= w[0].verifies);
    }
    assert!(
        releves.iter().all(|r| r.sessions_rx <= 1),
        "{nom} : plus d'une session de réception"
    );
    out
}

/// Scénario : tailles successives `(L, H, états)` (`None` : jusqu'à la fin).
fn scenario(nom: &str, plan: &[((u32, u32), Option<u64>)]) {
    let t0 = Instant::now();
    let w = Travail::nouveau(nom);
    let src = w.0.join("source.bin");
    let sha = fichier_source(&src, TAILLE_FICHIER);
    println!("scénario {nom} : fichier {TAILLE_FICHIER} o, SHA-256 {sha}");
    let mut em = Emetteur::ouvrir(&src, plan[0].0);
    let chunks = em.source.info.chunk_count;
    // Le manifeste annonce un même K pour tous les chunks (le dernier, plus court, est complété) :
    // chaque chunk exige au moins K symboles distincts pour être décodé.
    let k = u64::from(em.source.info.k);
    let symboles_source = u64::from(chunks) * k;
    println!("  {chunks} chunks, K = {k} symboles par chunk : {symboles_source} symboles au moins");
    let mut a = HorsLigne::nouveau(&w.0.join("rx_a"), chunks);
    let mut b = TempsReel::nouveau(&w.0.join("rx_b"));
    let mut camera = vec![0u8; CAMERA.0 * CAMERA.1];
    let (mut ra, mut rb) = (Vec::new(), Vec::new());
    let mut changements = Vec::new();
    let (mut seg, mut dans_seg) = (0usize, 0u64);
    let (mut fin_a, mut fin_b) = (None, None);
    let mut i = 0u64;
    while i < MAX_IMAGES && (fin_a.is_none() || fin_b.is_none()) {
        if plan[seg].1 == Some(dans_seg) {
            seg += 1;
            dans_seg = 0;
            em.changer(plan[seg].0);
            changements.push(i);
        }
        em.image_camera(&mut camera);
        dans_seg += 1;
        if fin_a.is_none() {
            let r = a.image(i, &camera);
            if r.complet {
                fin_a = Some(i);
            }
            ra.push(r);
        }
        if fin_b.is_none() {
            let r = b.image(i, &camera);
            if r.complet {
                fin_b = Some(i);
            }
            rb.push(r);
        }
        i += 1;
    }
    // (b) : la reconstruction peut s'achever après la dernière image (fils de décodage).
    if fin_b.is_none() {
        let v = attendre(&b.s, Duration::from_secs(30), |v| {
            TempsReel::releve(v).complet
        });
        if TempsReel::releve(&v).complet {
            fin_b = Some(i - 1);
        }
    }
    println!(
        "  images émises {i}, changements aux images {changements:?} ; (a) complet à l'image \
         {fin_a:?}, (b) complet (relevé de l'instantané) à l'image {fin_b:?}"
    );

    // (a) : changements de session, époques, abandons, réamorçages.
    let ev = |f: &dyn Fn(&Releve) -> bool| -> Vec<u64> {
        ra.iter()
            .enumerate()
            .filter(|(_, r)| f(r))
            .map(|(j, _)| j as u64)
            .collect()
    };
    let sessions: Vec<(u64, (u16, u16, u8))> = ra
        .iter()
        .enumerate()
        .filter_map(|(j, r)| r.session.map(|s| (j as u64, s)))
        .collect();
    let epoques = ev(&|r| r.epoque);
    let reamorcages = ev(&|r| r.reamorcage);
    let abandons: Vec<(u64, u64)> = ra
        .iter()
        .enumerate()
        .filter(|(_, r)| r.abandonnes > 0)
        .map(|(j, r)| (j as u64, r.abandonnes))
        .collect();
    println!(
        "  (a) session_change (image, L, H, M) : {sessions:?} ; nouvelles époques : {epoques:?} ; \
         états abandonnés (image, nombre) : {abandons:?} ; réamorçages : {reamorcages:?}"
    );
    let ca = analyser("(a)", &ra, &changements);
    let cb = analyser("(b)", &rb, &changements);

    // Le fichier n'est pas reconstruit pendant le premier segment.
    let c1 = changements[0] as usize;
    assert!(!ra[c1 - 1].complet && !rb[c1 - 1].complet);

    // (a) suit chaque changement : une nouvelle session à la géométrie émise, à la première image
    // relue de la nouvelle taille.
    for (k, ch) in ca.iter().enumerate() {
        let fit = fit_surface(plan[k + 1].0 .0, plan[k + 1].0 .1, HZ, &profil_seances()).unwrap();
        let attendu = (fit.frame.0, fit.frame.1, fit.module);
        let relu = ch.relu.expect("(a) : nouvelle taille jamais relue");
        assert!(
            sessions.contains(&(relu, attendu)),
            "(a) : pas de changement de session {attendu:?} à l'image {relu} : {sessions:?}"
        );
        assert!(epoques.contains(&relu));
        assert!(
            reamorcages.contains(&relu),
            "(a) : relecture sans réamorçage"
        );
    }
    let fin_a_i = fin_a.expect("(a) : fichier non reconstruit");
    let sha_a = a.finir(fin_a_i).expect("(a) : fichier non reconstruit");
    assert_eq!(sha_a, sha, "(a) : SHA-256 différent");
    let (statut_b, sha_b, final_b) = b.finir();
    assert_eq!(statut_b, "PASS", "(b) : statut {statut_b}");
    assert_eq!(
        sha_b.as_deref(),
        Some(sha.as_str()),
        "(b) : SHA-256 différent"
    );
    assert!(fin_b.is_some());

    // Conservation : ce qui a été acquis après le dernier changement ne suffit pas seul.
    let dernier_a = ca.last().unwrap();
    let apres_a = ra[fin_a_i as usize].symboles - dernier_a.avant.symboles;
    let dernier_b = cb.last().unwrap();
    let apres_b = final_b.symboles - dernier_b.avant.symboles;
    println!(
        "  conservation : {symboles_source} symboles distincts exigés ; acquis après le dernier \
         changement (a) {apres_a} sur {} au total, (b) {apres_b} sur {} au total",
        ra[fin_a_i as usize].symboles, final_b.symboles
    );
    assert!(
        apres_a < symboles_source,
        "(a) : conservation non démontrée"
    );
    assert!(
        apres_b < symboles_source,
        "(b) : conservation non démontrée"
    );
    println!(
        "  (a) SHA-256 {sha_a} conforme ; (b) SHA-256 {} conforme ; durée {:.1} s",
        sha_b.unwrap_or_default(),
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn trois_tailles_1080_720_540() {
    scenario(
        "trois",
        &[
            ((1920, 1080), Some(N1_TROIS)),
            ((1280, 720), Some(N2_TROIS)),
            ((960, 540), None),
        ],
    );
}

#[test]
fn deux_tailles_1080_720() {
    scenario(
        "deux",
        &[((1920, 1080), Some(N1_DEUX)), ((1280, 720), None)],
    );
}

/// Plus petites trames de la règle : 640 × 360 (M = 6, programme réduit `c2:3x4,c2:2x12`) et
/// 518 × 291 (M = 6, type unique de repli `c2:1`, relevé de la règle), une période (16 états)
/// montrée une fois chacun en image directe (fond noir, image caméra 800 × 480) ; au moins un
/// état entièrement décodé (bandeau lu, tous les blocs au CRC juste) pour chacune.
#[test]
fn plus_petites_trames_lisibles_en_image_directe() {
    const CAM: (usize, usize) = (800, 480);
    let w = Travail::nouveau("petites");
    let src = w.0.join("source.bin");
    fichier_source(&src, 64 * 1024);
    for (l, h, programme) in [(640u32, 360u32, "c2:3x4,c2:2x12"), (518, 291, "c2:1")] {
        let demande = profil_seances();
        let (mut source, fit) = Emetteur::preparer(&src, &demande, (l, h), COMPTEUR_INITIAL);
        println!("  {l} × {h} : {} ; palier {:?}", fit.summary(), fit.level);
        assert_eq!(fit.frame, (l as u16, h as u16));
        assert_eq!(fit.module, 6);
        assert_eq!(fit.program_text(), programme);
        let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
        let mut camera = vec![0u8; CAM.0 * CAM.1];
        let (x0, y0) = ((CAM.0 - l as usize) / 2, (CAM.1 - h as usize) / 2);
        let mut etats = Vec::new();
        let mut bandeaux = 0;
        for i in 0..16u64 {
            let st = source
                .next_into(i, Vec::new())
                .expect("état")
                .expect("émission continue");
            for y in 0..h as usize {
                camera[(y0 + y) * CAM.0 + x0..][..l as usize]
                    .copy_from_slice(&st.luma[y * l as usize..][..l as usize]);
            }
            let step = rx.push_frame(&FrameInput {
                index: i,
                ts: Some(i as i64 * PERIODE_NS),
                dropped_before: 0,
                luma: &camera,
                width: CAM.0,
                height: CAM.1,
            });
            bandeaux += usize::from(step.frame.headers.iter().any(Option::is_some));
            etats.extend(step.states);
        }
        etats.extend(rx.flush());
        let complets = etats
            .iter()
            .filter(|s| s.report.blocks > 0 && s.report.decoded == s.report.blocks)
            .count();
        let crc: usize = etats.iter().map(|s| s.report.lost_crc).sum();
        let blocs: usize = etats.iter().map(|s| s.report.blocks).sum();
        let decodes: usize = etats.iter().map(|s| s.report.decoded).sum();
        println!(
            "  {l} × {h} : images avec bandeau {bandeaux} / 16, états clos {}, entièrement \
             décodés {complets}, blocs décodés {decodes} / {blocs}, CRC faux {crc}",
            etats.len()
        );
        assert!(complets >= 1, "{l} × {h} : aucun état entièrement décodé");
    }
}
