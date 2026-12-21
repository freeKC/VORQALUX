//! Interface du module `.wasm` (C, sans wasm-bindgen) : une émission par instance du module (le
//! composant en crée une par élément, dans un Worker).
//!
//! Échanges de mémoire, sans `unsafe` côté Rust : le module réserve lui-même ses tampons et en
//! rend l'adresse dans sa mémoire linéaire ([`vq_web_input`], [`vq_web_name`]) ; l'hôte y écrit
//! entre deux appels, quand aucune référence Rust n'est active. Résultats : image de l'état
//! ([`vq_web_frame_ptr`], [`vq_web_frame_len`]) et texte UTF-8 (JSON ou message d'erreur,
//! [`vq_web_text_ptr`], [`vq_web_text_len`]) lus par l'hôte après l'appel ; leurs adresses ne
//! valent que jusqu'à l'appel suivant (la mémoire peut grandir).
//!
//! Codes de retour : 1 = fait, 0 = rien à faire (production finie), négatif = refus ou erreur,
//! message dans le texte (−1 état, −2 argument ou zone refusée par la règle, −3 préparation,
//! −4 émission, −5 zone refusée pour la vitesse webcam : le type émis n'y serait pas c6:0).
//!
//! Seule fonction importée de l'hôte : `vorqalux.progress(lus, total)` (deux `f64`), appelée
//! pendant la préparation pour la barre de progression (le Worker la relaie au fil principal).
//! Elle est appelée verrou interne pris : elle ne doit rappeler AUCUN export du module (le
//! module piégerait). Toute erreur fatale (piège, `unreachable`) laisse l'instance inutilisable
//! (verrou pris, tas incertain) : l'hôte doit la jeter et en créer une autre, ce que fait le
//! composant (Worker arrêté et recréé).
//!
//! L'hôte écrit dans le tampon du fichier, que le code Rust tient ensuite pour immuable
//! (`Arc<[u8]>`) : l'écriture a lieu avant `vq_web_prepare`, aucune référence Rust n'est alors
//! active ; c'est le contrat de cette interface, pas une garantie du compilateur.

use std::sync::{Arc, Mutex, MutexGuard};

use crate::moteur::{
    fit_json, plan_zone, Engine, PixelFormat, StateMeta, ZoneRefusal, MAX_FILE_BYTES,
};
use crate::reglages::Speed;

/// Version de cette interface (exports et JSON).
/// Version 2 : vitesse (`speed`, 0 = standard, 1 = rapide) en dernier argument de `vq_web_fit` et
/// `vq_web_start`.
/// Version 3 (émetteur Web 0.4) : vitesse 2 = webcam (programme à un type `c6:0x16`, refus −5
/// quand la zone ferait émettre un autre type) ; export [`vq_web_state_tours`] (tours du
/// carrousel achevés). Rien de retiré ni de changé de sens.
pub const WEB_ABI: u32 = 3;

#[derive(Default)]
struct State {
    /// Octets du fichier en cours d'écriture par l'hôte.
    input: Option<Arc<[u8]>>,
    /// Nom du fichier en cours d'écriture par l'hôte (UTF-8).
    name: Vec<u8>,
    engine: Option<Engine>,
    frame: Vec<u8>,
    text: Vec<u8>,
    last: Option<StateMeta>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g: MutexGuard<'_, Option<State>> = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(State::default))
}

fn reply(st: &mut State, r: Result<serde_json::Value, (i32, String)>) -> i32 {
    match r {
        Ok(v) => {
            st.text = v.to_string().into_bytes();
            1
        }
        Err((code, msg)) => {
            st.text = msg.into_bytes();
            code
        }
    }
}

/// Code et message d'un refus de zone : −2 (règle), −5 (vitesse webcam).
fn refusal(z: ZoneRefusal) -> (i32, String) {
    match z {
        ZoneRefusal::Rule(m) => (-2, m),
        ZoneRefusal::Webcam(m) => (-5, m),
    }
}

/// Adresse d'un tampon dans la mémoire linéaire du module (exacte sur wasm32).
fn addr(p: *const u8) -> u32 {
    p as usize as u32
}

#[cfg(target_arch = "wasm32")]
mod hote {
    #[link(wasm_import_module = "vorqalux")]
    extern "C" {
        fn progress(done: f64, total: f64);
    }

    /// Progression de la préparation, relayée à l'hôte.
    // `unsafe_code` autorisé pour ce seul appel d'une fonction importée (signature fixe de deux
    // nombres, aucun pointeur).
    #[allow(unsafe_code)]
    pub fn progres(done: u64, total: u64) {
        unsafe { progress(done as f64, total as f64) }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod hote {
    /// Sans hôte (tests natifs) : rien.
    pub fn progres(_done: u64, _total: u64) {}
}

// `unsafe_code` autorisé sur chaque export pour le seul `no_mangle` (nom de symbole non décoré) ;
// aucun bloc `unsafe`, aucun pointeur lu par Rust.

/// Version de l'interface.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_web_abi() -> u32 {
    WEB_ABI
}

/// Taille maximale d'un fichier (octets).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_web_max_file_bytes() -> f64 {
    MAX_FILE_BYTES as f64
}

/// Réserve le tampon des octets du fichier (`len` octets, mis à zéro) et rend son adresse ; 0 si
/// `len` est nul ou au-delà de la taille maximale (texte : motif). Libère le fichier précédent.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_web_input(len: u32) -> u32 {
    with(|st| {
        st.engine = None;
        st.input = None;
        st.last = None;
        if len == 0 || u64::from(len) > MAX_FILE_BYTES {
            st.text = format!("fichier de {len} octets refusé : 1 à {MAX_FILE_BYTES} octets")
                .into_bytes();
            return 0;
        }
        // Allocation unique à la taille exacte (itérateur de longueur connue).
        let mut buf: Arc<[u8]> = std::iter::repeat_n(0u8, len as usize).collect();
        let p = Arc::get_mut(&mut buf).map_or(0, |b| addr(b.as_mut_ptr()));
        st.input = Some(buf);
        p
    })
}

/// Plus grand nom de fichier accepté par [`vq_web_name`] (octets UTF-8). Le manifeste n'en garde
/// que 128 (forme assainie, tronquée) ; le composant tronque déjà à 128 octets.
pub const MAX_NAME_BYTES: u32 = 1024;

/// Réserve le tampon du nom du fichier, EXACTEMENT `len` octets UTF-8, et rend son adresse ;
/// 0 (rien réservé, texte : motif) au-delà de [`MAX_NAME_BYTES`] : l'hôte n'écrit jamais plus que
/// ce qu'il a demandé et obtenu.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_web_name(len: u32) -> u32 {
    with(|st| {
        if len > MAX_NAME_BYTES {
            st.name = Vec::new();
            st.text = format!("nom de {len} octets refusé : {MAX_NAME_BYTES} au plus").into_bytes();
            return 0;
        }
        st.name = vec![0u8; len as usize];
        addr(st.name.as_mut_ptr())
    })
}

/// Prépare le fichier écrit dans les deux tampons (SHA-256, Merkle, manifeste) ; progression par
/// l'import `vorqalux.progress`. Texte : JSON du fichier préparé (nom, taille, SHA-256,
/// identifiant du manifeste, étiquette, chunks).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_web_prepare() -> i32 {
    with(|st| {
        let r = (|| {
            let data = st
                .input
                .take()
                .ok_or((-1, "aucun fichier : vq_web_input d'abord".to_string()))?;
            let name = String::from_utf8(std::mem::take(&mut st.name))
                .map_err(|_| (-2, "nom de fichier : UTF-8 invalide".to_string()))?;
            let name = if name.trim().is_empty() {
                "fichier.bin".to_string()
            } else {
                name
            };
            let engine = Engine::prepare(&name, data, &mut hote::progres).map_err(|e| (-3, e))?;
            let v = engine.info().json();
            st.engine = Some(engine);
            Ok(v)
        })();
        reply(st, r)
    })
}

/// Trame que la règle partagée décide pour la zone `width × height` (pixels physiques, marge
/// retirée) à `hz` pour la vitesse `speed` (0 standard, 1 rapide, 2 webcam), sans émission (texte :
/// JSON de la trame, ou refus motivé).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_web_fit(width: u32, height: u32, hz: f64, speed: u32) -> i32 {
    with(|st| {
        let r = match Speed::from_code(speed) {
            None => Err((
                -2,
                format!("vitesse {speed} inconnue (0 standard, 1 rapide, 2 webcam)"),
            )),
            Some(sp) => plan_zone(width, height, hz, sp)
                .map(|f| fit_json(&f, sp))
                .map_err(refusal),
        };
        reply(st, r)
    })
}

/// Démarre l'émission du fichier préparé dans la zone donnée, cadence mesurée `hz`, premier
/// compteur `counter`, vitesse `speed` (0 standard, 1 rapide, 2 webcam ; texte : JSON de la trame
/// et du fichier). Code −2 : zone refusée par la règle (trop petite, fréquence invalide) ; −5 :
/// zone refusée pour la vitesse webcam (type émis autre que c6:0) ; à distinguer des autres
/// erreurs (−1, −4). Aucun état n'est produit après un refus.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_web_start(width: u32, height: u32, hz: f64, counter: u32, speed: u32) -> i32 {
    with(|st| {
        st.last = None;
        let Some(sp) = Speed::from_code(speed) else {
            st.text =
                format!("vitesse {speed} inconnue (0 standard, 1 rapide, 2 webcam)").into_bytes();
            return -2;
        };
        let r = match st.engine.as_mut() {
            None => Err((-1, "aucun fichier préparé".to_string())),
            Some(e) => match plan_zone(width, height, hz, sp) {
                Err(z) => {
                    e.halt();
                    Err(refusal(z))
                }
                Ok(_) => {
                    e.set_speed(sp);
                    e.start(width, height, hz, counter).map_err(|m| (-4, m))
                }
            },
        };
        reply(st, r)
    })
}

/// Poursuit la même émission dans une nouvelle zone (changement de taille, reprise) : nouvelle
/// session sur les mêmes octets, compteur continué (texte : JSON de la trame et du fichier).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_web_restart(width: u32, height: u32, hz: f64) -> i32 {
    with(|st| {
        st.last = None;
        let r = match st.engine.as_mut() {
            None => Err((-1, "aucun fichier préparé".to_string())),
            Some(e) => e.restart(width, height, hz).map_err(|m| (-4, m)),
        };
        reply(st, r)
    })
}

/// Produit l'état suivant dans le tampon d'image (`format` : 1 luminance, 4 RGBA). 1 : état
/// écrit ; 0 : production finie ; négatif : erreur (texte).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_web_next(format: u32) -> i32 {
    with(|st| {
        let Some(fmt) = PixelFormat::from_code(format) else {
            st.text = format!("format de pixels {format} inconnu (1 ou 4)").into_bytes();
            return -2;
        };
        let Some(e) = st.engine.as_mut() else {
            st.text = "aucun fichier préparé".as_bytes().to_vec();
            return -1;
        };
        match e.next_into(&mut st.frame, fmt) {
            Ok(Some(m)) => {
                st.last = Some(m);
                1
            }
            Ok(None) => 0,
            Err(m) => {
                st.text = m.into_bytes();
                -4
            }
        }
    })
}

/// Adresse de l'image du dernier état.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_web_frame_ptr() -> u32 {
    with(|st| addr(st.frame.as_ptr()))
}

/// Longueur (octets) de l'image du dernier état.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_web_frame_len() -> u32 {
    with(|st| st.frame.len() as u32)
}

/// Compteur du bandeau du dernier état.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_web_state_counter() -> u32 {
    with(|st| st.last.map_or(0, |m| m.counter))
}

/// Rang du type du dernier état (−1 : session à un type ou aucun état).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_web_state_type() -> i32 {
    with(|st| st.last.and_then(|m| m.type_index).map_or(-1, |t| t as i32))
}

/// Rang du dernier état dans l'émission courante.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_web_state_seq() -> f64 {
    with(|st| st.last.map_or(-1.0, |m| m.seq as f64))
}

/// Tours du carrousel achevés dans l'émission courante, une fois le dernier état produit
/// (`StateMeta::tours` ; −1 sans état). Remis à 0 par chaque démarrage et chaque reprise (le
/// carrousel d'une nouvelle session repart de sa première fenêtre) : le compte cumulé à travers
/// les reprises est tenu par le composant.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_web_state_tours() -> f64 {
    with(|st| st.last.map_or(-1.0, |m| m.tours as f64))
}

/// Arrête l'émission (plus aucun état produit) ; le fichier reste préparé pour une reprise.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_web_halt() {
    with(|st| {
        if let Some(e) = st.engine.as_mut() {
            e.halt();
        }
        st.last = None;
        st.frame = Vec::new();
    })
}

/// Libère tout (fichier, émission, tampons).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_web_close() {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    *g = None;
}

/// Adresse du dernier texte (JSON ou message d'erreur, UTF-8).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_web_text_ptr() -> u32 {
    with(|st| addr(st.text.as_ptr()))
}

/// Longueur (octets) du dernier texte.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_web_text_len() -> u32 {
    with(|st| st.text.len() as u32)
}

/// Texte du dernier appel (tests natifs).
pub fn last_text() -> String {
    with(|st| String::from_utf8_lossy(&st.text).into_owned())
}
