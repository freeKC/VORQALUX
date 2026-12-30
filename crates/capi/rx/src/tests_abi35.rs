//! Ajout de l'ABI 3.5 (précision du 2026-12-30 de l'ADR 0018), essayé par les points d'entrée
//! `extern "C"` : `VQRX_CONSENT_MANUAL_AUTO_RESUME`, qui reprend sans nouvel accord un contenu déjà
//! accepté dans ce magasin, et lui seul. Caméra identité, une image par état montré : SIMULATION,
//! valide la chaîne logicielle, pas le canal optique. Le redémarrage du processus lui-même est
//! essayé par le programme C (`tests/exemple_c.rs`).

#![allow(unsafe_code)]

use std::ffi::{c_char, CStr};
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::Value;
use sha2::{Digest, Sha256};
use vq_abi::status::*;

use crate::exports::*;
use crate::tests_abi31::{emitted_frames, emitted_frames_named, frame, last_error, H, W};
use crate::types::*;

const SIZE: usize = 60_000;
const COUNT: usize = 60;
const ASK: u32 = VQRX_CONSENT_MANUAL;
const AUTO: u32 = VQRX_CONSENT_MANUAL_AUTO_RESUME;

fn tempdir() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("vqrx-capi-35-")
        .tempdir()
        .expect("dossier temporaire")
}

fn data(mut s: u64) -> Vec<u8> {
    (0..SIZE)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 24) as u8
        })
        .collect()
}

fn try_open(root: &Path, consent: u32) -> (i32, u64) {
    try_open_with(root, consent, 1 << 30)
}

fn try_open_with(root: &Path, consent: u32, budget: u64) -> (i32, u64) {
    let root = root.to_str().unwrap();
    let adv = r#"{"input_queue": 4096, "degrade": false}"#;
    let c = VqrxConfig {
        struct_size: std::mem::size_of::<VqrxConfig>() as u32,
        consent,
        storage_root: root.as_ptr().cast(),
        storage_root_len: root.len(),
        disk_budget: budget,
        max_file_size: 0,
        expected_sha256: [0; 32],
        advanced_json: adv.as_ptr().cast(),
        advanced_json_len: adv.len(),
    };
    let mut h = 0u64;
    (unsafe { vqrx_open(&c, &mut h) }, h)
}

fn open(root: &Path, consent: u32) -> u64 {
    let (code, h) = try_open(root, consent);
    assert_eq!(code, VQ_OK, "{}", last_error());
    h
}

fn confirm(h: u64, id: &[u8; 32]) -> i32 {
    unsafe { vqrx_confirm(h, id.as_ptr()) }
}

fn hexa(id: &[u8; 32]) -> String {
    id.iter().map(|x| format!("{x:02x}")).collect()
}

fn progress(h: u64) -> VqrxProgressInfo {
    let mut p = VqrxProgressInfo::zeroed();
    assert_eq!(unsafe { vqrx_progress(h, &mut p) }, VQ_OK);
    p
}

fn offer(h: u64) -> Option<VqrxOffer> {
    let mut o = VqrxOffer::zeroed();
    match unsafe { vqrx_pending_offer(h, &mut o) } {
        VQ_OK => Some(o),
        code => {
            assert_eq!(code, VQ_NO_EVENT, "{}", last_error());
            None
        }
    }
}

fn result(h: u64) -> (VqrxResult, Value) {
    let mut r = VqrxResult::zeroed();
    let code = unsafe { vqrx_finalize(h, &mut r) };
    assert_eq!(code, VQ_OK, "{}", last_error());
    let mut buf = vec![0 as c_char; 1 << 20];
    let mut n = 0usize;
    let code = unsafe { vqrx_result_json(h, buf.as_mut_ptr(), buf.len(), &mut n) };
    assert_eq!(code, VQ_OK, "{}", last_error());
    let text = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_str().unwrap();
    (r, serde_json::from_str(text).unwrap())
}

/// Soumet les images une à une, chacune traitée avant la suivante, et appelle `seen` après chacune ;
/// s'arrête quand `seen` rend vrai. Rend le nombre d'images soumises.
fn feed(h: u64, frames: &[Vec<u8>], mut seen: impl FnMut(&VqrxProgressInfo) -> bool) -> usize {
    for (k, y8) in frames.iter().enumerate() {
        let f = frame(y8, VQ_PIXEL_Y8, W, H, W);
        assert_eq!(
            unsafe { vqrx_submit_frame(h, &f) },
            VQ_OK,
            "{}",
            last_error()
        );
        let t0 = Instant::now();
        let p = loop {
            let p = progress(h);
            if p.frames_processed >= p.frames_accepted {
                break p;
            }
            assert!(t0.elapsed() < Duration::from_secs(60), "image non traitée");
            std::thread::sleep(Duration::from_millis(1));
        };
        if seen(&p) {
            return k + 1;
        }
    }
    frames.len()
}

/// Reçoit une partie de `frames` avec un accord explicite, puis ferme. Rend le nombre d'images
/// données, l'identifiant et les symboles détenus.
fn interrupt(root: &Path, consent: u32, frames: &[Vec<u8>]) -> (usize, [u8; 32], u64) {
    let h = open(root, consent);
    let mut id = None;
    let mut held = 0;
    let n = feed(h, frames, |p| {
        if id.is_none() {
            if let Some(o) = offer(h) {
                assert_eq!(o.flags & VQRX_OFFER_RESUMABLE, 0, "contenu nouveau");
                assert_eq!(unsafe { vqrx_confirm(h, o.session_id.as_ptr()) }, VQ_OK);
                id = Some(o.session_id);
            }
            return false;
        }
        held = p.symbols_useful;
        held > 0
    });
    assert_eq!(
        progress(h).chunks_verified,
        0,
        "réception incomplète voulue"
    );
    assert_eq!(vqrx_destroy(h), VQ_OK);
    (n, id.expect("offre vue"), held)
}

/// Un contenu jamais accepté est offert, un contenu accepté puis interrompu reprend seul à la
/// réouverture, à partir de ce qu'il avait, et finit sans aucune offre ; même magasin rouvert avec
/// VQRX_CONSENT_MANUAL : il est redemandé.
#[test]
fn an_accepted_content_resumes_without_a_new_consent() {
    let bytes = data(0x5EED_0035);
    let frames = emitted_frames(&bytes, COUNT);
    let d = tempdir();
    let (n, id, held) = interrupt(d.path(), AUTO, &frames);

    // Nouvel accord exigé : offert, marqué reprise, rien ne reprend.
    let h = open(d.path(), ASK);
    let seen = feed(h, &frames[n..], |_| offer(h).is_some());
    let o = offer(h).expect("offre");
    assert_eq!((o.flags, o.session_id), (VQRX_OFFER_RESUMABLE, id));
    let p = progress(h);
    assert_eq!(p.state, VQRX_STATE_AWAIT_CONFIRMATION);
    assert_eq!(p.flags & VQRX_PROGRESS_HAS_SESSION, 0);
    assert_eq!(vqrx_destroy(h), VQ_OK);

    // Reprise automatique : aucune offre, les symboles gardés comptent dès la reprise.
    let h = open(d.path(), AUTO);
    let mut first = None;
    feed(h, &frames[n + seen..], |p| {
        assert!(
            offer(h).is_none(),
            "aucune question pour un contenu accepté"
        );
        if p.flags & VQRX_PROGRESS_HAS_SESSION != 0 && first.is_none() {
            first = Some(p.symbols_useful);
        }
        p.state == VQRX_STATE_COMPLETE
    });
    assert!(first.expect("session reprise") >= held);
    let (r, j) = result(h);
    assert_eq!(r.status, VQRX_RESULT_PASS, "{}", j["reason"]);
    assert_eq!(r.session_id, id);
    assert_eq!(r.sha256, <[u8; 32]>::from(Sha256::digest(&bytes)));
    let c = &j["snapshot"]["rx_counters"];
    assert_eq!(
        (&c["sessions_resumed"], &c["sessions_created"]),
        (&1.into(), &0.into())
    );
    assert_eq!(vqrx_destroy(h), VQ_OK);
}

/// Ce qui n'est pas ce contenu accepté est demandé : offre vue mais jamais acceptée, un octet changé,
/// autre nom, autre magasin, session supprimée. Rien n'est écrit avant l'accord.
#[test]
fn anything_else_is_still_asked() {
    let bytes = data(0x5EED_0135);
    let frames = emitted_frames(&bytes, COUNT);
    let d = tempdir();
    let asked = |root: &Path, frames: &[Vec<u8>], id: Option<[u8; 32]>, what: &str| {
        let h = open(root, AUTO);
        feed(h, frames, |_| offer(h).is_some());
        let o = offer(h).unwrap_or_else(|| panic!("{what} : offre attendue"));
        assert_eq!(o.flags & VQRX_OFFER_RESUMABLE, 0, "{what}");
        if let Some(id) = id {
            assert_eq!(o.session_id, id, "{what}");
        }
        assert_eq!(progress(h).flags & VQRX_PROGRESS_HAS_SESSION, 0, "{what}");
        assert_eq!(vqrx_destroy(h), VQ_OK);
        std::fs::read_dir(root.join("sessions")).unwrap().count()
    };
    // Vue deux fois, jamais acceptée : la voir ne vaut pas accord.
    let store = d.path().join("m");
    for _ in 0..2 {
        assert_eq!(asked(&store, &frames, None, "jamais accepté"), 0);
    }
    let (_, id, _) = interrupt(&store, AUTO, &frames);
    let mut other = bytes.clone();
    other[SIZE / 2] ^= 1;
    assert_eq!(
        asked(&store, &emitted_frames(&other, 20), None, "un octet changé"),
        1
    );
    let renamed = emitted_frames_named("autre.bin", &bytes, 20);
    assert_eq!(asked(&store, &renamed, None, "autre nom"), 1);
    assert_eq!(
        asked(&d.path().join("n"), &frames, Some(id), "autre magasin"),
        0
    );
    let root = store.to_str().unwrap();
    assert_eq!(
        unsafe { vqrx_delete_session(root.as_ptr().cast(), root.len(), id.as_ptr()) },
        VQ_OK
    );
    assert_eq!(asked(&store, &frames, Some(id), "session supprimée"), 0);
    // Valeur suivante : refusée, jamais prise pour un accord.
    assert_eq!(try_open(&store, 3).0, VQ_E_INVALID_CONFIG);
}

/// Contenu déjà publié et revu : COMPLETE sans offre, même fichier, rien n'est reçu de nouveau. Fichier
/// publié retiré du magasin sans supprimer sa session : jamais COMPLETE ; offert, et l'accord dit
/// pourquoi il ne peut pas être rendu (relecture du 2026-12-30, constat 9).
#[test]
fn a_published_content_comes_back_complete() {
    let bytes = data(0x5EED_0235);
    let frames = emitted_frames(&bytes, COUNT);
    let d = tempdir();
    let (_, id, _) = interrupt(d.path(), AUTO, &frames);
    let run = || {
        let h = open(d.path(), AUTO);
        let n = feed(h, &frames, |p| {
            assert!(offer(h).is_none());
            p.state == VQRX_STATE_COMPLETE
        });
        let out = result(h);
        assert_eq!(vqrx_destroy(h), VQ_OK);
        (n, out)
    };
    let (n1, (r1, j1)) = run();
    let (n2, (r2, _)) = run();
    assert_eq!((r1.status, r1), (VQRX_RESULT_PASS, r2));
    assert!(n2 < n1, "{n2} images au lieu de {n1}");
    std::fs::remove_file(j1["final_file"]["path"].as_str().unwrap()).unwrap();
    let h = open(d.path(), AUTO);
    feed(h, &frames, |p| {
        assert_ne!(p.state, VQRX_STATE_COMPLETE);
        offer(h).is_some()
    });
    assert_eq!(confirm(h, &id), VQ_E_CORRUPT, "{}", last_error());
    assert_eq!(progress(h).state, VQRX_STATE_AWAIT_CONFIRMATION);
    assert_eq!(vqrx_destroy(h), VQ_OK);
}

/// Relecture du 2026-12-30, constat 1 : un contenu accepté autrefois, offert pendant la réception d'un
/// autre et laissé sans accord, n'est ni reçu ni publié dans cette réception, même la place libre.
#[test]
fn an_unanswered_offer_is_never_resumed() {
    let (a, b) = (data(0x5EED_1335), data(0x5EED_1435));
    let (fa, fb) = (emitted_frames(&a, COUNT), emitted_frames(&b, COUNT));
    let d = tempdir();
    let (_, idb, _) = interrupt(d.path(), AUTO, &fb);
    let h = open(d.path(), AUTO);
    feed(h, &fa, |_| offer(h).is_some());
    let ida = offer(h).unwrap().session_id;
    assert_eq!(confirm(h, &ida), VQ_OK);
    feed(h, &fb, |_| offer(h).is_some());
    let o = offer(h).expect("second contenu offert");
    assert_eq!((o.flags, o.session_id), (VQRX_OFFER_RESUMABLE, idb));
    assert_eq!(progress(h).state, VQRX_STATE_RECEIVING, "premier non fermé");
    // Pas d'accord. Le premier finit, le second est revu en entier.
    feed(h, &fa, |p| p.state == VQRX_STATE_AWAIT_CONFIRMATION);
    assert_eq!(progress(h).chunks_verified, 1);
    feed(h, &fb, |p| {
        assert_eq!(p.state, VQRX_STATE_AWAIT_CONFIRMATION);
        false
    });
    let (r, j) = result(h);
    assert_eq!(
        (r.status, r.session_id),
        (VQRX_RESULT_PASS, ida),
        "{}",
        j["reason"]
    );
    assert_eq!(vqrx_destroy(h), VQ_OK);
    let published = d.path().join("sessions").join(hexa(&idb)).join("final");
    assert!(!published.exists(), "contenu non accepté publié");
}

/// Relecture du 2026-12-30, constat 3 : un autre contenu, déjà publié hier et jamais offert, passe
/// entre la fin du fichier accepté et la finalisation. Le résultat est le fichier accepté, avec les deux
/// consentements.
#[test]
fn the_result_is_the_content_that_just_finished() {
    let (a, b) = (data(0x5EED_2335), data(0x5EED_2435));
    let (fa, fb) = (emitted_frames(&a, COUNT), emitted_frames(&b, COUNT));
    for consent in [ASK, AUTO] {
        let d = tempdir();
        let mut last = None;
        for f in [&fb, &fa] {
            let h = open(d.path(), consent);
            feed(h, f, |_| offer(h).is_some());
            let id = offer(h).unwrap().session_id;
            assert_eq!(confirm(h, &id), VQ_OK);
            feed(h, f, |p| p.state == VQRX_STATE_COMPLETE);
            assert_eq!(progress(h).state, VQRX_STATE_COMPLETE);
            if last.is_some() {
                feed(h, &fb, |_| false);
                assert_eq!(offer(h).map(|o| o.session_id), last, "seulement offert");
            }
            let (r, j) = result(h);
            assert_eq!(
                (r.status, r.session_id),
                (VQRX_RESULT_PASS, id),
                "{}",
                j["reason"]
            );
            assert_eq!(vqrx_destroy(h), VQ_OK);
            last = Some(id);
        }
    }
}

/// Relecture du 2026-12-30, constat 4 : reprise impossible (données de travail perdues et budget plus
/// petit, magasin de symboles abîmé). Mêmes offre et erreur à l'accord qu'avec VQRX_CONSENT_MANUAL.
#[test]
fn a_failed_resume_is_offered_and_the_consent_says_why() {
    let bytes = data(0x5EED_3335);
    let frames = emitted_frames(&bytes, COUNT);
    for consent in [ASK, AUTO] {
        for (budget, want) in [(1 << 20, VQ_E_INSUFFICIENT_STORAGE), (1 << 30, VQ_E_IO)] {
            let d = tempdir();
            let (_, id, _) = interrupt(d.path(), consent, &frames);
            let dir = d.path().join("sessions").join(hexa(&id));
            if want == VQ_E_IO {
                std::fs::remove_dir_all(dir.join("symbols")).unwrap();
                std::fs::write(dir.join("symbols"), b"x").unwrap();
            } else {
                std::fs::remove_file(dir.join("file.part")).unwrap();
            }
            let (code, h) = try_open_with(d.path(), consent, budget);
            assert_eq!(code, VQ_OK, "{}", last_error());
            feed(h, &frames, |_| offer(h).is_some());
            let o = offer(h).expect("offre après l'échec");
            assert_eq!((o.flags, o.session_id), (VQRX_OFFER_RESUMABLE, id));
            assert_eq!(confirm(h, &id), want, "{}", last_error());
            assert_eq!(vqrx_destroy(h), VQ_OK);
        }
    }
}

/// Magasin où `frames` a été accepté : reçu en partie, ou en entier et publié. Rend l'identifiant.
fn accepted(root: &Path, frames: &[Vec<u8>], whole: bool) -> [u8; 32] {
    let (_, id, _) = interrupt(root, AUTO, frames);
    if whole {
        let h = open(root, AUTO);
        feed(h, frames, |p| p.state == VQRX_STATE_COMPLETE);
        assert_eq!(result(h).0.status, VQRX_RESULT_PASS);
        assert_eq!(vqrx_destroy(h), VQ_OK);
    }
    id
}

/// Second tour de relecture, constat 2 (S1) : une question sur un contenu NOUVEAU est à l'écran ; un
/// contenu accepté hier passe devant la caméra. Il est offert, rien ne démarre. Confirmé, il est reçu ;
/// s'il était déjà publié, il est rendu tout de suite, même si l'autre contenu est revu aussitôt.
#[test]
fn nothing_starts_while_a_question_waits() {
    let (fa, fb) = (
        emitted_frames(&data(0x5EED_4335), COUNT),
        emitted_frames(&data(0x5EED_4435), COUNT),
    );
    for whole in [false, true] {
        let d = tempdir();
        let idb = accepted(d.path(), &fb, whole);
        let h = open(d.path(), AUTO);
        feed(h, &fa, |_| offer(h).is_some());
        assert_eq!(offer(h).unwrap().flags, 0, "contenu nouveau");
        feed(h, &fb, |p| {
            assert_eq!(p.flags & VQRX_PROGRESS_HAS_SESSION, 0);
            assert_eq!(p.chunks_verified, 0);
            false
        });
        assert_eq!(offer(h).map(|o| o.session_id), Some(idb));
        assert_eq!(progress(h).state, VQRX_STATE_AWAIT_CONFIRMATION);
        assert_eq!(confirm(h, &idb), VQ_OK);
        feed(h, &fa[..4], |_| false);
        if !whole {
            feed(h, &fb, |p| p.chunks_verified == 1);
        }
        assert_eq!(progress(h).chunks_verified, 1);
        let (r, j) = result(h);
        assert_eq!(
            (r.status, r.session_id),
            (VQRX_RESULT_PASS, idb),
            "{}",
            j["reason"]
        );
        assert_eq!(vqrx_destroy(h), VQ_OK);
    }
}

/// S2 : accord au mauvais identifiant, puis contenu connu. S3 : reprise impossible, puis autre contenu
/// connu. Dans les deux cas, offert seulement.
#[test]
fn nothing_starts_after_a_failure() {
    let f: Vec<_> = (0..3)
        .map(|k| emitted_frames(&data(0x5EED_5035 + k), COUNT))
        .collect();
    let only_offered = |h: u64, frames: &[Vec<u8>], id: [u8; 32]| {
        feed(h, frames, |p| {
            assert_eq!(p.flags & VQRX_PROGRESS_HAS_SESSION, 0);
            false
        });
        let o = offer(h).expect("offre");
        assert_eq!((o.flags, o.session_id), (VQRX_OFFER_RESUMABLE, id));
        assert_eq!(vqrx_destroy(h), VQ_OK);
    };
    let d = tempdir();
    let known = accepted(d.path(), &f[1], false);
    let h = open(d.path(), AUTO);
    feed(h, &f[0], |_| offer(h).is_some());
    assert_eq!(confirm(h, &[9; 32]), VQ_E_UNKNOWN_SESSION);
    only_offered(h, &f[1], known);

    let broken = known;
    let other = accepted(d.path(), &f[2], false);
    let symbols = d
        .path()
        .join("sessions")
        .join(hexa(&broken))
        .join("symbols");
    std::fs::remove_dir_all(&symbols).unwrap();
    std::fs::write(&symbols, b"x").unwrap();
    let h = open(d.path(), AUTO);
    feed(h, &f[1], |_| offer(h).is_some());
    only_offered(h, &f[2], other);
}

/// Contenu déjà publié, accepté juste avant que l'image suivante ne fasse offrir un autre contenu : l'accord
/// relève aussitôt le fichier. Sinon l'offre masque la fin, et vqrx_finalize ne rend rien, selon le moment
/// où tombe le tour périodique : d'où plusieurs essais.
#[test]
fn a_published_content_is_kept_when_another_is_offered_at_once() {
    let fa = emitted_frames(&data(0x5EED_4335), 8);
    let fb = emitted_frames(&data(0x5EED_4435), COUNT);
    let d = tempdir();
    let idb = accepted(d.path(), &fb, true);
    let offered = |h: u64, id: [u8; 32]| offer(h).is_some_and(|o| o.session_id == id);
    let asked = || {
        let h = open(d.path(), AUTO);
        feed(h, &fa, |_| offer(h).is_some());
        feed(h, &fb, |_| offered(h, idb));
        h
    };
    let h = asked();
    let n = feed(h, &fa, |_| !offered(h, idb));
    assert!(!offered(h, idb), "l'autre contenu remplace l'offre");
    assert_eq!(vqrx_destroy(h), VQ_OK);
    let mut lost = 0;
    for _ in 0..3 {
        let h = asked();
        feed(h, &fa[..n - 1], |_| false);
        assert_eq!(confirm(h, &idb), VQ_OK);
        feed(h, &fa[n - 1..n], |_| false);
        assert!(offer(h).is_some(), "autre contenu offert aussitôt");
        let (r, _) = result(h);
        lost += usize::from((r.status, r.session_id) != (VQRX_RESULT_PASS, idb));
        assert_eq!(vqrx_destroy(h), VQ_OK);
    }
    assert_eq!(lost, 0, "fichiers non rendus, sur 3");
}
