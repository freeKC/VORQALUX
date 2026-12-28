//! Interface du module `.wasm` (C, sans wasm-bindgen) : une session de réception par instance du
//! module (le composant en crée une par élément, dans un Worker).
//!
//! Échanges de mémoire, sans `unsafe` côté Rust : le module réserve lui-même ses tampons et en
//! rend l'adresse dans sa mémoire linéaire ([`vq_rx_frame_buffer`] : EXACTEMENT la longueur
//! demandée) ; l'hôte y écrit entre deux appels, quand aucune référence Rust n'est active, sans
//! jamais dépasser cette longueur. Résultats : texte UTF-8 (JSON ou message d'erreur,
//! [`vq_rx_text_ptr`], [`vq_rx_text_len`]) et morceau du fichier remis ([`vq_rx_out_ptr`]), lus
//! par l'hôte après l'appel ; leurs adresses ne valent que jusqu'à l'appel suivant (la mémoire
//! peut grandir).
//!
//! Codes de retour : 1 = fait (ou nombre d'octets pour [`vq_rx_export_read`]), 0 = rien (fin du
//! fichier), négatif = refus ou erreur, message dans le texte (−1 état, −2 argument, −3 image,
//! −4 récepteur).
//!
//! Erreur fatale (piège WebAssembly : mémoire refusée, défaut) : l'instance est PERDUE, l'hôte
//! doit la jeter et en créer une neuve (le verrou de l'état peut rester pris ; défaut C1 relevé sur
//! l'émetteur, `web/receiver/README.md` § 5). Le composant le fait pour toute exception venue du
//! module.
//!
//! Seule fonction importée de l'hôte : `vorqalux.now_ms()` (un `f64`, horloge monotone en ms),
//! lue entre les étages pour les durées ; aucune décision n'en dépend. Elle ne doit rappeler aucun
//! export (le verrou de l'état est pris pendant l'appel).

use std::sync::{Mutex, MutexGuard};

use crate::moteur::{Degrade, Engine, PixelFormat, Plane, Timings, MAX_FILE_BYTES, MAX_SIDE};

/// Version de cette interface (exports et JSON) ; le composant exige l'égalité, le `.js` et le
/// `.wasm` vont ensemble. 2 : [`vq_rx_classify_delivered`] ajoutée, rien d'autre ne change.
/// 3 : [`vq_rx_fingerprint`] et [`vq_rx_finish`] ajoutées ; sans elles, rien ne change.
pub const WEB_RX_ABI: u32 = 3;

/// Plus grand tampon d'image accepté (octets) : une image RGBA 3840 × 2160 en demande 33 177 600.
pub const MAX_FRAME_BYTES: u32 = 40 * 1024 * 1024;

/// Plus grand morceau du fichier remis par appel (octets).
pub const MAX_EXPORT_CHUNK: u32 = 4 * 1024 * 1024;

#[derive(Default)]
struct State {
    engine: Option<Engine>,
    /// Argument texte écrit par l'hôte ([`vq_rx_arg`]).
    arg: Vec<u8>,
    frame: Vec<u8>,
    out: Vec<u8>,
    text: Vec<u8>,
    last: Timings,
    degrade: Degrade,
    fingerprint: bool,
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

/// Adresse d'un tampon dans la mémoire linéaire du module (exacte sur wasm32).
fn addr(p: *const u8) -> u32 {
    p as usize as u32
}

#[cfg(target_arch = "wasm32")]
mod hote {
    #[link(wasm_import_module = "vorqalux")]
    extern "C" {
        fn now_ms() -> f64;
    }

    /// Horloge de l'hôte (ms).
    // `unsafe_code` autorisé pour ce seul appel d'une fonction importée (aucun argument, un
    // nombre rendu).
    #[allow(unsafe_code)]
    pub fn horloge() -> f64 {
        unsafe { now_ms() }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod hote {
    /// Sans hôte (tests natifs) : horloge du processus.
    pub fn horloge() -> f64 {
        crate::moteur::native_clock()
    }
}

// `unsafe_code` autorisé sur chaque export pour le seul `no_mangle` (nom de symbole non décoré) ;
// aucun bloc `unsafe`, aucun pointeur lu par Rust.

/// Version de l'interface.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_abi() -> u32 {
    WEB_RX_ABI
}

/// Taille maximale d'un fichier reçu (octets) que le module accepte.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_max_file_bytes() -> f64 {
    MAX_FILE_BYTES as f64
}

/// Plus grand côté d'image accepté (pixels).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_max_side() -> u32 {
    MAX_SIDE
}

/// Ouvre une session neuve (la précédente est libérée), fichier d'au plus `max_file` octets
/// (ramené à 1..=taille maximale du module). Texte : JSON de l'état.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_open(max_file: f64) -> i32 {
    with(|st| {
        st.engine = None;
        st.out = Vec::new();
        let max = if max_file.is_finite() && max_file >= 1.0 {
            max_file.min(MAX_FILE_BYTES as f64) as u64
        } else {
            MAX_FILE_BYTES
        };
        let r = Engine::with_degrade(max, hote::horloge, st.degrade)
            .map(|mut e| {
                if st.fingerprint {
                    e.enable_fingerprint();
                }
                let v = e.status();
                st.engine = Some(e);
                v
            })
            .map_err(|e| (-4, e));
        reply(st, r)
    })
}

/// Réserve le tampon d'argument texte (`len` octets exactement, au plus 256) et rend son
/// adresse ; 0 au-delà.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_arg(len: u32) -> u32 {
    with(|st| {
        if len > 256 {
            st.text = format!("argument de {len} octets refusé : 256 au plus").into_bytes();
            return 0;
        }
        st.arg = vec![0u8; len as usize];
        addr(st.arg.as_ptr())
    })
}

/// Fichier refusé plus tôt sur la page : identifiant de manifeste (64 caractères hexadécimaux)
/// écrit dans le tampon d'argument. 1 : retenu ; négatif : argument illisible ou aucune session.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_refuse_id() -> i32 {
    with(|st| {
        let id = std::str::from_utf8(&st.arg)
            .ok()
            .filter(|t| t.len() == 64)
            .and_then(|t| {
                let mut id = [0u8; 32];
                for (i, b) in id.iter_mut().enumerate() {
                    *b = u8::from_str_radix(t.get(2 * i..2 * i + 2)?, 16).ok()?;
                }
                Some(id)
            });
        match (st.engine.as_mut(), id) {
            (None, _) => {
                st.text = b"aucune session".to_vec();
                -1
            }
            (_, None) => {
                st.text = "identifiant de manifeste illisible (64 chiffres hexadécimaux)"
                    .as_bytes()
                    .to_vec();
                -2
            }
            (Some(e), Some(id)) => {
                e.refuse_id(id);
                1
            }
        }
    })
}

/// Dégradation des sessions ouvertes ENSUITE (mesures) : `ldpc_cap` plafond d'itérations LDPC
/// (0 : 50, celui du format), `type_skip` 1 ou 0. Sans appel : [`Degrade::default`].
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_degrade(ldpc_cap: u32, type_skip: u32) {
    with(|st| {
        st.degrade = Degrade {
            ldpc_cap: (ldpc_cap > 0).then_some(ldpc_cap.min(50)),
            type_skip: type_skip != 0,
        };
    })
}

/// Empreintes du décodage des sessions ouvertes ENSUITE (`on` : 1 ou 0 ; sans appel : 0) : l'état
/// ([`vq_rx_status`]) porte alors l'objet `fingerprint`, aux six champs et définitions de
/// `snapshot.fingerprint` des autres liaisons (`crates/capi/README.md`, « Corpus commun »). Elles
/// portent sur ce que le module a décodé : les comparer demande `vq_rx_degrade(0, 0)`.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_fingerprint(on: u32) {
    with(|st| st.fingerprint = on != 0);
}

/// Réserve le tampon d'image (`len` octets exactement, contenu indéfini) et rend son adresse ; 0
/// si `len` est nul ou au-delà de [`MAX_FRAME_BYTES`] (texte : motif). Le tampon est gardé d'une
/// image à l'autre tant que `len` ne change pas.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_frame_buffer(len: u32) -> u32 {
    with(|st| {
        if len == 0 || len > MAX_FRAME_BYTES {
            st.text = format!("tampon d'image de {len} octets refusé : 1 à {MAX_FRAME_BYTES}")
                .into_bytes();
            return 0;
        }
        if st.frame.len() != len as usize {
            st.frame = Vec::new();
            st.frame.resize(len as usize, 0);
        }
        addr(st.frame.as_ptr())
    })
}

/// Soumet l'image écrite dans le tampon : `format` (1 luminance, 4 RGBA, 5 BGRA), `width` ×
/// `height` pixels, rangées de `stride` octets à partir de `offset` ; `ts_ms` : horodatage (ms) ;
/// `dropped` : images perdues ou sautées depuis la précédente. 1 : traitée ; négatif : refus
/// (texte).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_submit(
    format: u32,
    width: u32,
    height: u32,
    offset: u32,
    stride: u32,
    ts_ms: f64,
    dropped: u32,
) -> i32 {
    with(|st| {
        let Some(fmt) = PixelFormat::from_code(format) else {
            st.text = format!("format de pixels {format} inconnu (1, 4 ou 5)").into_bytes();
            return -2;
        };
        let State {
            engine,
            frame,
            text,
            last,
            ..
        } = st;
        let Some(e) = engine.as_mut() else {
            *text = b"aucune session : vq_rx_open d'abord".to_vec();
            return -1;
        };
        let plane = Plane {
            data: frame,
            format: fmt,
            width,
            height,
            offset: offset as usize,
            stride: stride as usize,
        };
        match e.submit(&plane, ts_ms, u64::from(dropped)) {
            Ok(()) => {
                *last = e.last_timings();
                1
            }
            Err(m) => {
                *text = m.into_bytes();
                -3
            }
        }
    })
}

/// Fin du flux, après la dernière image : ferme et décode les états encore ouverts. Sans effet une
/// fois le fichier reçu, comme [`vq_rx_submit`]. Texte : JSON de l'état. 1 : fait ; −1 : aucune
/// session.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_finish() -> i32 {
    with(|st| {
        let r = match st.engine.as_mut() {
            None => Err((-1, "aucune session".to_string())),
            Some(e) => {
                e.finish_stream();
                Ok(e.status())
            }
        };
        reply(st, r)
    })
}

/// Durée (ms) de l'étage `i` pour la dernière image traitée : 0 front, 1 assemblage,
/// 2 étalonnage, 3 LDPC, 4 transport, 5 total ; NaN hors de ces rangs.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_timing(i: u32) -> f64 {
    with(|st| {
        st.last
            .values()
            .get(i as usize)
            .copied()
            .unwrap_or(f64::NAN)
    })
}

/// État de la session (texte : JSON).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_status() -> i32 {
    with(|st| {
        let r = match &st.engine {
            Some(e) => Ok(e.status()),
            None => Err((-1, "aucune session".to_string())),
        };
        reply(st, r)
    })
}

/// Réponse du visiteur à la question `seq` (`accept` : 1 « Recevoir », 0 « Refuser »). Texte :
/// JSON de l'état, ou motif du refus (question remplacée entre-temps).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_answer(seq: u32, accept: u32) -> i32 {
    with(|st| {
        let r = match st.engine.as_mut() {
            None => Err((-1, "aucune session".to_string())),
            Some(e) => e
                .answer(seq, accept != 0)
                .map(|()| e.status())
                .map_err(|m| (-2, m)),
        };
        reply(st, r)
    })
}

/// Ouvre la remise du fichier reçu (texte : JSON nom, taille, SHA-256).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_export_open() -> i32 {
    with(|st| {
        let r = match st.engine.as_mut() {
            None => Err((-1, "aucune session".to_string())),
            Some(e) => e.export_open().map_err(|m| (-4, m)),
        };
        reply(st, r)
    })
}

/// Lit au plus `max` octets suivants du fichier reçu dans le tampon de sortie
/// ([`vq_rx_out_ptr`]) ; rend leur nombre, 0 en fin de fichier, négatif en erreur (texte).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_export_read(max: u32) -> i32 {
    with(|st| {
        let n = max.clamp(1, MAX_EXPORT_CHUNK) as usize;
        let State {
            engine, out, text, ..
        } = st;
        let Some(e) = engine.as_mut() else {
            *text = b"aucune session".to_vec();
            return -1;
        };
        if out.len() != n {
            *out = vec![0u8; n];
        }
        match e.export_read(out) {
            Ok(k) => k as i32,
            Err(m) => {
                *text = m.into_bytes();
                -4
            }
        }
    })
}

/// Adresse du tampon de sortie (morceau du fichier lu par [`vq_rx_export_read`]).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_out_ptr() -> u32 {
    with(|st| addr(st.out.as_ptr()))
}

/// Fin de la remise (texte : JSON octets remis, SHA-256 recalculé sur eux, `verified`).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_export_finish() -> i32 {
    with(|st| {
        let r = match st.engine.as_mut() {
            None => Err((-1, "aucune session".to_string())),
            Some(e) => e.export_finish().map_err(|m| (-4, m)),
        };
        st.out = Vec::new();
        reply(st, r)
    })
}

/// Sens du fichier reçu et vérifié de la session : fichier, texte ou lien (ADR 0019), par la règle
/// du cœur `vq_rx::delivered::classify_delivered`, celle de `vqrx_classify_delivered` (interface C)
/// et de `nativeClassifyDelivered` (Android). Texte : JSON `vorqalux-delivered-1`. 1 : fait ;
/// négatif : aucune session (−1), aucun fichier reçu ou fichier relu différent (−4), message dans
/// le texte.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_classify_delivered() -> i32 {
    with(|st| {
        let r = match st.engine.as_mut() {
            None => Err((-1, "aucune session".to_string())),
            Some(e) => e.classify_delivered().map_err(|m| (-4, m)),
        };
        let (code, text) = match r {
            Ok(json) => (1, json),
            Err(e) => e,
        };
        st.text = text.into_bytes();
        code
    })
}

/// Libère tout (session, fichier, tampons).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_close() {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    *g = None;
}

/// Adresse du dernier texte (JSON ou message d'erreur, UTF-8).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_text_ptr() -> u32 {
    with(|st| addr(st.text.as_ptr()))
}

/// Longueur (octets) du dernier texte.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn vq_rx_text_len() -> u32 {
    with(|st| st.text.len() as u32)
}

/// Texte du dernier appel (tests natifs).
pub fn last_text() -> String {
    with(|st| String::from_utf8_lossy(&st.text).into_owned())
}
