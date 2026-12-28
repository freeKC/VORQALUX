//! Chaque cible, en Rust stable, sur ses graines puis sur des mutations pseudo-aléatoires à graine
//! fixe. Ce n'est pas une campagne de fuzzing : rien n'est guidé par la couverture.
//!
//! Pour chaque entrée : aucune panique, une durée et un pic d'allocation bornés. Réglages :
//! `VQ_FUZZ_ESSAIS` (mutations par cible, 3 000 par défaut), `VQ_FUZZ_SECONDES` (durée au plus par
//! cible, 40 par défaut), `VQ_FUZZ_GRAINE` (graine des mutations), `VQ_FUZZ_CIBLE` (une seule
//! cible). Une entrée fautive est écrite dans le dossier temporaire du système, et son chemin donné.

use std::alloc::{GlobalAlloc, Layout, System};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use vq_fuzz_cibles::graines::graines;
use vq_fuzz_cibles::lecture::Alea;
use vq_fuzz_cibles::transport::PUBLICATIONS;
use vq_fuzz_cibles::{Cible, CIBLES};

/// Octets alloués en plus, au plus, par une entrée (une image FF1 à types mêlés, ses observations et
/// ses permutations comprises).
const PIC_MAX: usize = 192 << 20;
/// Octets vivants au plus dans tout le processus : au-delà, l'allocation échoue, pour ne pas
/// épuiser la mémoire du poste si une cible trouve une allocation sans borne.
const VIVANT_MAX: usize = 700 << 20;
/// Durée au plus d'une entrée. Large : cinq images d'états indécodables demandent chacune plusieurs
/// décodages LDPC complets, une seconde pièce avec les contrôles de débordement de cette construction.
const DUREE_MAX: Duration = Duration::from_secs(60);

struct Compteur;
static VIVANT: AtomicUsize = AtomicUsize::new(0);
static PIC: AtomicUsize = AtomicUsize::new(0);

fn plus(n: usize) -> bool {
    let v = VIVANT.fetch_add(n, Ordering::Relaxed) + n;
    if v > VIVANT_MAX {
        VIVANT.fetch_sub(n, Ordering::Relaxed);
        return false;
    }
    PIC.fetch_max(v, Ordering::Relaxed);
    true
}

// SAFETY : chaque méthode transmet ses arguments tels quels à l'allocateur du système ; seuls des
// compteurs atomiques s'ajoutent, et un refus rend le pointeur nul prévu par le contrat.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Compteur {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if !plus(l.size()) {
            return std::ptr::null_mut();
        }
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        if !plus(l.size()) {
            return std::ptr::null_mut();
        }
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        VIVANT.fetch_sub(l.size(), Ordering::Relaxed);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if !plus(n) {
            return std::ptr::null_mut();
        }
        VIVANT.fetch_sub(l.size(), Ordering::Relaxed);
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static ALLOCATEUR: Compteur = Compteur;

/// Les essais se partagent les compteurs de mémoire : un seul à la fois.
static UN_SEUL: Mutex<()> = Mutex::new(());

fn reglage(nom: &str, defaut: u64) -> u64 {
    std::env::var(nom)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(defaut)
}

/// Joue une entrée ; rend sa durée et son pic d'allocation, ou ce qui ne va pas.
fn joue(c: &Cible, entree: &[u8]) -> Result<(Duration, usize), String> {
    let avant = VIVANT.load(Ordering::Relaxed);
    PIC.store(avant, Ordering::Relaxed);
    let t = Instant::now();
    let r = catch_unwind(AssertUnwindSafe(|| (c.f)(entree)));
    let duree = t.elapsed();
    let pic = PIC.load(Ordering::Relaxed).saturating_sub(avant);
    match r {
        Err(e) => Err(e
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| e.downcast_ref::<&str>().map(|s| (*s).to_owned()))
            .unwrap_or_else(|| "panique".to_owned())),
        Ok(()) if duree > DUREE_MAX => Err(format!("durée {duree:?}")),
        Ok(()) if pic > PIC_MAX => Err(format!("pic d'allocation de {pic} octets")),
        Ok(()) => Ok((duree, pic)),
    }
}

/// Une mutation de `base` : une à quatre retouches parmi celles des outils courants.
fn mute(base: &[u8], autres: &[(String, Vec<u8>)], max: usize, a: &mut Alea) -> Vec<u8> {
    const VALEURS: [u8; 8] = [0, 1, 0x7f, 0x80, 0xff, 0xfe, 16, 64];
    let mut v = base.to_vec();
    for _ in 0..1 + a.sous(4) {
        let n = v.len();
        let i = a.sous(n);
        match a.sous(9) {
            0 if n > 0 => v[i] ^= 1 << a.sous(8),
            1 if n > 0 => v[i] = a.u64() as u8,
            2 if n > 0 => v[i] = VALEURS[a.sous(8)],
            3 => {
                let ajout = 1 + a.sous(8);
                let o = a.octets(ajout);
                v.splice(i..i, o);
            }
            4 if n > 0 => {
                let fin = n.min(i + 1 + a.sous(16));
                v.drain(i..fin);
            }
            // Morceau recopié ailleurs.
            5 if n > 0 => {
                let fin = n.min(i + 1 + a.sous(32));
                let morceau = v[i..fin].to_vec();
                let j = a.sous(v.len() + 1);
                v.splice(j..j, morceau);
            }
            // Début de l'une, fin d'une autre.
            6 if !autres.is_empty() => {
                let b = &autres[a.sous(autres.len())].1;
                v.truncate(i);
                v.extend_from_slice(&b[a.sous(b.len() + 1)..]);
            }
            7 => v.truncate(i),
            _ => {
                let ajout = 1 + a.sous(64);
                v.extend(a.octets(ajout));
            }
        }
    }
    v.truncate(max);
    v
}

#[test]
fn chaque_cible_sur_ses_graines_et_leurs_mutations() {
    let _un = UN_SEUL.lock().unwrap_or_else(|e| e.into_inner());
    let essais = reglage("VQ_FUZZ_ESSAIS", 3_000);
    let secondes = reglage("VQ_FUZZ_SECONDES", 40);
    let graine = reglage("VQ_FUZZ_GRAINE", 0x5EED);
    let seule = std::env::var("VQ_FUZZ_CIBLE").ok();
    let mut fautes = Vec::new();
    println!("cible             graines  mutations  durée max    pic max");
    for (rang, c) in CIBLES.iter().enumerate() {
        if seule.as_deref().is_some_and(|s| s != c.nom) {
            continue;
        }
        let g = graines(c.nom);
        assert!(!g.is_empty(), "{} : aucune graine", c.nom);
        // Premier passage : il prépare le matériel gardé de la cible, hors des mesures.
        let _ = catch_unwind(|| (c.f)(&g[0].1));
        let mut alea = Alea::new(graine ^ (rang as u64) << 32);
        let debut = Instant::now();
        let (mut duree, mut pic, mut n) = (Duration::ZERO, 0, 0u64);
        let mut lente = Vec::new();
        let mut fautes_ici = 0;
        let mut un = |entree: &[u8], quoi: String, fautes: &mut Vec<String>| match joue(c, entree) {
            Ok((d, p)) => {
                if d > duree {
                    duree = d;
                    lente = entree.to_vec();
                }
                pic = pic.max(p);
                0
            }
            Err(e) => {
                let f = std::env::temp_dir().join(format!("vq-fuzz-{}-{}", c.nom, fautes.len()));
                let _ = std::fs::write(&f, entree);
                fautes.push(format!("{}, {quoi} ({}) : {e}", c.nom, f.display()));
                1
            }
        };
        for (nom, o) in &g {
            assert!(o.len() <= c.max, "{}/{nom} : {} octets", c.nom, o.len());
            fautes_ici += un(o, nom.clone(), &mut fautes);
        }
        while n < essais && debut.elapsed().as_secs() < secondes && fautes_ici < 5 {
            let base = &g[alea.sous(g.len())].1;
            let entree = mute(base, &g, c.max, &mut alea);
            fautes_ici += un(&entree, format!("mutation {n}"), &mut fautes);
            n += 1;
        }
        println!(
            "{:<17} {:>7} {n:>10} {:>7} ms {:>7} Kio",
            c.nom,
            g.len(),
            duree.as_millis(),
            pic >> 10
        );
        if duree > Duration::from_secs(3) {
            let f = std::env::temp_dir().join(format!("vq-fuzz-lente-{}", c.nom));
            let _ = std::fs::write(&f, &lente);
            println!("    la plus longue : {}", f.display());
        }
    }
    assert!(fautes.is_empty(), "\n{}", fautes.join("\n"));
}

/// Entrées sans rapport avec le format : vide, zéros, uns, octets quelconques de toutes tailles.
#[test]
fn chaque_cible_sur_des_octets_quelconques() {
    let _un = UN_SEUL.lock().unwrap_or_else(|e| e.into_inner());
    for c in CIBLES {
        let mut alea = Alea::new(1);
        let mut entrees = vec![Vec::new(), vec![0; c.max], vec![0xff; c.max]];
        entrees.extend((0..40).map(|i| alea.octets(1 + c.max * i / 40)));
        for e in entrees {
            joue(c, &e).unwrap_or_else(|m| panic!("{} : {m} : {e:02x?}", c.nom));
        }
    }
}

/// Les graines des cibles qui portent une réception vont jusqu'au fichier publié : sans cela, les
/// mutations ne feraient que tourner autour des premiers refus.
#[test]
fn les_graines_atteignent_la_publication() {
    let _un = UN_SEUL.lock().unwrap_or_else(|e| e.into_inner());
    let minimum = [
        ("recepteur_v1", 6),
        ("ingestion_ff1", 5),
        ("reprise_session", 15),
        ("image_ff1", 5),
        ("image_p0", 2),
    ];
    let mut manque = Vec::new();
    for (nom, attendu) in minimum {
        let c = CIBLES.iter().find(|c| c.nom == nom).expect("cible");
        let publiees: Vec<String> = graines(nom)
            .into_iter()
            .filter(|(_, o)| {
                let avant = PUBLICATIONS.with(|p| p.get());
                (c.f)(o);
                PUBLICATIONS.with(|p| p.get()) > avant
            })
            .map(|(n, _)| n)
            .collect();
        println!("{nom} : {} graines publiées, {publiees:?}", publiees.len());
        if publiees.len() < attendu {
            manque.push(nom);
        }
    }
    assert!(manque.is_empty(), "graines sans effet : {manque:?}");
}

/// Les graines du dépôt sont celles que le programme `graines` écrit.
#[test]
fn les_graines_du_depot_sont_a_jour() {
    let racine = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../graines");
    for c in CIBLES {
        let g = graines(c.nom);
        for (nom, o) in &g {
            let p = racine.join(c.nom).join(nom);
            assert_eq!(std::fs::read(&p).ok().as_ref(), Some(o), "{}", p.display());
        }
        let presentes = std::fs::read_dir(racine.join(c.nom))
            .expect("dossier")
            .count();
        assert_eq!(presentes, g.len(), "{} : graines en trop", c.nom);
    }
}

/// Une enveloppe libFuzzer par cible, qui ne fait que l'appeler.
#[test]
fn chaque_cible_a_son_enveloppe() {
    let racine = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let manifeste = std::fs::read_to_string(racine.join("Cargo.toml")).expect("fuzz/Cargo.toml");
    for c in CIBLES {
        let nom = c.nom;
        let source = std::fs::read_to_string(racine.join(format!("fuzz_targets/{nom}.rs")))
            .unwrap_or_else(|e| panic!("{nom} : {e}"));
        assert!(
            source.contains(&format!("vq_fuzz_cibles::cible_{nom}(data)")),
            "{nom}"
        );
        assert!(manifeste.contains(&format!(
            "name = \"{nom}\"\npath = \"fuzz_targets/{nom}.rs\""
        )));
    }
}
