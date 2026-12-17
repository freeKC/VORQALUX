//! Chemin HORS ÉCRAN du profil rapide FF1 (`send --profile fast --offscreen DOSSIER`, ADR 0012
//! lot L5) : même session, même producteur d'états, même rendu et même fil de pré-calcul
//! ([`FastPipeline`]) que le chemin fenêtre, mêmes comptes de présentation ([`Presenter`]) et
//! même journal ([`Ff1TxLog`]) ; ni fenêtre, ni GPU. L'horloge de présentation est SIMULÉE
//! (période exacte `1/hz`) ; avec `--paced`, chaque présentation attend son instant réel et un
//! état non prêt à temps est prolongé, comme à l'écran (sans écran : ce n'est pas une mesure
//! d'affichage).
//!
//! Sorties dans DOSSIER :
//! * `states.jsonl` : une ligne par état préparé (rang, compteur, SHA-256 de l'image, décalage
//!   dans `states.raw`, durées de préparation, composition) ;
//! * `states.raw` (`--store raw`) : images luma concaténées, `L × H` octets par état, sans
//!   en-tête (la valeur affichée de chaque pixel, R = V = B) ;
//! * `summary.json` : bilan (réglages, quantiles des durées de préparation, empreinte du flux).
//!
//! `--verify` recalcule ensuite chaque état par un rendu de référence DIRECT de la
//! bibliothèque (nouvelle session, nouveau `Ff1StateProducer`, nouvelle géométrie, rendu
//! séquentiel `Ff1Renderer` sans pré-calcul ni recyclage de tampons, et pour les deux premiers
//! états la fonction unique `vq_ff1::render_state`) et compte les octets d'écart (critère
//! du lot L5 : 0 octet sur 100 états). C'est un contrôle de PLOMBERIE (fil de pré-calcul,
//! recyclage des tampons, pool de rendu) : la référence vient du même producteur et du même rendu,
//! elle ne peut détecter aucune erreur de ceux-ci. La preuve indépendante est la relecture des
//! images par le récepteur (`tests/ff1_croise.rs`, `research/tools/ff1_croise.sh`).
//!
//! Session à types mêlés (`--program`, révision FF1-H § 3) : chaque état est rendu avec la
//! géométrie de son type ; `states.jsonl` et les lignes `state` du journal portent en plus
//! `type_index`, `cell` et `code` de l'état, `summary.json` et la ligne `start` l'objet
//! `emission.program` (période, types, table `T`). `--verify` reconstruit producteur et rendu
//! par type à part, et rend les premiers états par `render_state` avec le bandeau de leur type.

use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use serde::Serialize;
use sha2::{Digest, Sha256};
use vq_ff1::{Ff1CodeSet, Ff1Header};
use vq_sched::{FastConfig, PolicyChoice, TxConfig, TxSession};

use super::cadence::TxPlatform;
use super::fast_log::{Ff1TxLog, Ff1TxLogSummary, FF1_TXLOG_FORMAT};
use super::fast_present::{PresentSummary, Presenter, StateMeta};
use super::fast_prod::{
    producer_and_renderer, EmissionInfo, EndReason, Event, FastPipeline, FastSource, Next,
    PreparedState,
};
use super::fast_settings::{
    fast_config, framing_for, random_counter, FastSettings, Framing, Store,
};
use super::prepare::{hex, same_file};
use super::txlog::TxLogTarget;

/// Nature recopiée dans le bilan et le journal.
pub const NATURE: &str = "simulation, sans écran";

/// Délai maximal d'attente d'un état (pré-calcul bloqué).
const STATE_TIMEOUT: Duration = Duration::from_secs(120);

/// États rendus aussi par la fonction unique `vq_ff1::render_state` à la vérification.
const ONE_SHOT_STATES: u64 = 2;

/// Résultat de `--verify`.
#[derive(Debug, Clone, Default, Serialize)]
pub struct VerifyOutcome {
    pub reference: &'static str,
    pub states: u64,
    /// Octets comparés un à un (images brutes, `--store raw`) ; 0 sinon.
    pub bytes_compared: u64,
    pub bytes_differing: u64,
    pub states_differing: u64,
    /// Empreintes SHA-256 comparées (toujours).
    pub sha256_compared: u64,
    pub sha256_mismatches: u64,
    /// États rendus aussi par `vq_ff1::render_state` (codes décidés seulement).
    pub one_shot_states: u64,
    pub one_shot_differing: u64,
    pub wall_s: f64,
}

/// Fichiers écrits.
#[derive(Debug, Clone, Serialize)]
pub struct OffscreenFiles {
    pub dir: String,
    pub index: String,
    pub raw: Option<String>,
    pub summary: String,
}

/// Bilan du chemin hors écran.
#[derive(Debug, Clone, Serialize)]
pub struct OffscreenOutcome {
    pub nature: &'static str,
    pub txlog_format: &'static str,
    pub screen: (u16, u16),
    pub hz: f64,
    pub hold: u32,
    pub nominal_states_per_s: f64,
    pub paced: bool,
    pub emission: EmissionInfo,
    /// Fin de la production (`None` : arrêt par --duration).
    pub end_reason: Option<EndReason>,
    pub presents: PresentSummary,
    /// États préparés et indexés.
    pub states_indexed: u64,
    pub raw_bytes: u64,
    /// SHA-256 de la concaténation des empreintes (32 octets) des états, dans l'ordre.
    pub stream_sha256: String,
    pub wall_s: f64,
    pub precalc_priority_raised: bool,
    pub warnings: Vec<String>,
    pub files: OffscreenFiles,
    pub txlog: Option<Ff1TxLogSummary>,
    pub verify: Option<VerifyOutcome>,
}

/// Ligne de `states.jsonl`.
#[derive(Debug, Serialize)]
struct IndexLine<'a> {
    seq: u64,
    counter: u32,
    /// Session mêlée seulement : rang du type de l'état, sa cellule et son code.
    #[serde(skip_serializing_if = "Option::is_none")]
    type_index: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cell: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<u8>,
    tour: u64,
    window: u32,
    sha256: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    offset: Option<u64>,
    len: usize,
    prep_ms: f64,
    symbols_ms: f64,
    render_ms: f64,
    manifest_blocks: u32,
    data_blocks: u32,
    catchup_blocks: u32,
    padding_blocks: u32,
    data_symbols: u32,
}

/// Ouvre la session d'émission d'un fichier (préparation SHA-256 et Merkle). L'ordonnancement P0
/// de la session n'est pas utilisé par le profil rapide (seul `symbols_into` sert).
pub fn open_session(file: &Path) -> Result<TxSession, String> {
    TxSession::open(
        file,
        &TxConfig {
            policy: PolicyChoice::P0Carousel,
            ..TxConfig::default()
        },
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .map_err(|e| format!("{} : {e}", file.display()))
}

/// Ligne `start` du journal ; libellé de l'horloge et identité du logiciel fournis par l'hôte
/// (`platform`).
#[allow(clippy::too_many_arguments)] // champs indépendants de la ligne, tous nommés
pub fn start_line(
    nature: &str,
    info: &EmissionInfo,
    hold: u32,
    hz: f64,
    screen: String,
    t_ns_ref: u64,
    utc_ref: Option<String>,
    warnings: &[String],
    platform: TxPlatform,
) -> serde_json::Value {
    serde_json::json!({
        "type": "start",
        "format": FF1_TXLOG_FORMAT,
        // Identité donnée par l'hôte (émetteur de bureau : nom du binaire `vorqalux`, pas
        // celui du paquet `vorqalux-desktop` depuis MIG-1b).
        "software": {"name": platform.software.name, "version": platform.software.version},
        "nature": nature,
        "profile": "fast",
        "screen": screen,
        "refresh_hz": hz,
        "hold": hold,
        "nominal_states_per_s": hz / f64::from(hold),
        "emission": info,
        "clock": platform.clock_label,
        "t_ns_ref": t_ns_ref,
        "utc_ref": utc_ref,
        "warnings": warnings,
    })
}

/// Pré-calcul de la session `session` sur l'écran `width × height` : trame (format, ou
/// programme validé type par type sur cet écran), réglages du carrousel ; `platform` : horloge
/// et crochet de fil de l'hôte ([`FastSource::new`]).
pub fn source_for(
    session: TxSession,
    width: u32,
    height: u32,
    s: &FastSettings,
    platform: TxPlatform,
) -> Result<(FastSource, Framing, FastConfig), String> {
    let framing = framing_for(width, height, s)?;
    let config = fast_config(s, session.manifest().chunk_count);
    let counter0 = s.initial_counter.unwrap_or_else(random_counter);
    let src = FastSource::new(
        session,
        &framing,
        s.codes,
        config,
        counter0,
        s.render_threads,
        platform,
    )?;
    Ok((src, framing, config))
}

/// Attend l'instant `target_ns` de l'horloge monotone `now_ns` (sommeil puis attente active
/// courte).
fn wait_until(now_ns: fn() -> u64, target_ns: u64) {
    loop {
        let now = now_ns();
        if now >= target_ns {
            return;
        }
        let left = target_ns - now;
        if left > 2_000_000 {
            std::thread::sleep(Duration::from_nanos(left - 1_500_000));
        } else {
            std::thread::yield_now();
        }
    }
}

/// Lance le chemin hors écran. Aucune fenêtre n'est ouverte, aucun GPU n'est utilisé.
/// `platform` : horloge de l'hôte (ancre du journal, origine de l'horloge simulée, attente de
/// `--paced`) et crochet de fil du pré-calcul.
pub fn run(
    file: &Path,
    s: &FastSettings,
    txlog: Option<&TxLogTarget>,
    platform: TxPlatform,
) -> Result<OffscreenOutcome, String> {
    let o = s
        .offscreen
        .as_ref()
        .ok_or("chemin hors écran non demandé")?;
    std::fs::create_dir_all(&o.dir).map_err(|e| format!("{} : {e}", o.dir.display()))?;
    let wall = Instant::now();
    let session = open_session(file)?;
    let (src, framing, config) = source_for(
        session,
        u32::from(o.width),
        u32::from(o.height),
        s,
        platform,
    )?;
    let info = src.info.clone();
    let counter0 = info.initial_counter;
    let warnings = s.warnings();
    let index_path = o.dir.join("states.jsonl");
    let raw_path = (o.store == Store::Raw).then(|| o.dir.join("states.raw"));
    let summary_path = o.dir.join("summary.json");
    for p in [Some(&index_path), raw_path.as_ref(), Some(&summary_path)]
        .into_iter()
        .flatten()
    {
        if same_file(p, file) {
            return Err(format!(
                "{} désigne le fichier à diffuser : refusé (il serait écrasé)",
                p.display()
            ));
        }
    }
    let mut index = BufWriter::new(
        File::create(&index_path).map_err(|e| format!("{} : {e}", index_path.display()))?,
    );
    let mut raw = match &raw_path {
        Some(p) => Some(BufWriter::with_capacity(
            1 << 22,
            File::create(p).map_err(|e| format!("{} : {e}", p.display()))?,
        )),
        None => None,
    };
    let t_base = (platform.now_ns)();
    let mut log = match txlog {
        Some(t) => Some(
            Ff1TxLog::create(
                &t.path,
                t.max_bytes,
                &start_line(
                    NATURE,
                    &info,
                    s.hold,
                    o.hz,
                    format!("{}×{} simulé", o.width, o.height),
                    t_base,
                    None,
                    &warnings,
                    platform,
                ),
            )
            .map_err(|e| format!("journal {} : {e}", t.path.display()))?,
        ),
        None => None,
    };
    let pipeline = FastPipeline::spawn(src, s.max_states).map_err(|e| e.to_string())?;
    let mut presenter = Presenter::new(s.hold, o.hz, o.paced);
    let period = 1e9 / o.hz;
    let mut stream = Sha256::new();
    let mut shas: Vec<String> = Vec::new();
    let mut raw_bytes = 0u64;
    let mut next: Option<StateMeta> = None;
    let mut ended: Option<EndReason> = None;
    let mut t_first: Option<u64> = None;
    let mut n = 0u64;
    let frame_len = usize::from(o.width) * usize::from(o.height);

    // Réception d'un état : empreinte, image brute, index, tampon rendu au pré-calcul.
    let mut take = |st: PreparedState,
                    index: &mut BufWriter<File>,
                    raw: &mut Option<BufWriter<File>>|
     -> Result<StateMeta, String> {
        if st.luma.len() != frame_len {
            return Err(format!(
                "état {} : {} octets au lieu de {frame_len}",
                st.seq,
                st.luma.len()
            ));
        }
        let digest = Sha256::digest(&st.luma);
        stream.update(digest);
        let sha = hex(&digest);
        let offset = match raw.as_mut() {
            Some(w) => {
                w.write_all(&st.luma)
                    .map_err(|e| format!("states.raw : {e}"))?;
                let off = raw_bytes;
                raw_bytes += st.luma.len() as u64;
                Some(off)
            }
            None => None,
        };
        let line = IndexLine {
            seq: st.seq,
            counter: st.counter,
            type_index: st.kind.map(|k| k.index),
            cell: st.kind.map(|k| k.cell),
            code: st.kind.map(|k| k.code),
            tour: st.tour,
            window: st.window,
            sha256: &sha,
            offset,
            len: st.luma.len(),
            prep_ms: st.prep_ms,
            symbols_ms: st.symbols_ms,
            render_ms: st.render_ms,
            manifest_blocks: st.counts.manifest_blocks,
            data_blocks: st.counts.data_blocks,
            catchup_blocks: st.counts.catchup_blocks,
            padding_blocks: st.counts.padding_blocks,
            data_symbols: st.counts.data_symbols,
        };
        serde_json::to_writer(&mut *index, &line)
            .map_err(|e| e.to_string())
            .and_then(|()| index.write_all(b"\n").map_err(|e| e.to_string()))
            .map_err(|e| format!("states.jsonl : {e}"))?;
        let mut meta = StateMeta::of(&st);
        meta.sha256 = Some(sha.clone());
        shas.push(sha);
        pipeline.recycle(st.luma);
        Ok(meta)
    };
    let mut handle = |ev: Next,
                      next: &mut Option<StateMeta>,
                      ended: &mut Option<EndReason>,
                      index: &mut BufWriter<File>,
                      raw: &mut Option<BufWriter<File>>,
                      blocking: bool|
     -> Result<(), String> {
        match ev {
            Next::Ready(Event::State(st)) => *next = Some(take(st, index, raw)?),
            Next::Ready(Event::End(r)) => *ended = Some(r),
            Next::Ready(Event::Failed(e)) => return Err(format!("émission arrêtée : {e}")),
            Next::Pending if blocking => {
                return Err(format!(
                    "pré-calcul : aucun état en {} s",
                    STATE_TIMEOUT.as_secs()
                ))
            }
            Next::Pending => {}
            Next::Closed => return Err("fil de pré-calcul arrêté".into()),
        }
        Ok(())
    };

    // Origine de l'horloge : première présentation (après l'amorçage du pré-calcul).
    let mut base: Option<u64> = None;
    loop {
        // Instant (simulé) de la présentation n.
        let target = base.map(|b| b + (n as f64 * period).round() as u64);
        if let (Some(max), Some(t0), Some(t)) = (s.max_seconds, t_first, target) {
            if t.saturating_sub(t0) as f64 >= max * 1e9 {
                break;
            }
        }
        let mut underflow = false;
        // Cadencé : retrait non bloquant à chaque rafraîchissement ; le premier état (amorçage)
        // et, non cadencé, chaque état sont attendus.
        let blocking = !o.paced || presenter.current_seq().is_none();
        if next.is_none() && ended.is_none() && (o.paced || presenter.needs_next()) {
            let ev = if blocking {
                pipeline.next_timeout(STATE_TIMEOUT)
            } else {
                pipeline.try_next()
            };
            handle(ev, &mut next, &mut ended, &mut index, &mut raw, blocking)?;
        }
        if presenter.needs_next() {
            match next.take() {
                Some(meta) => {
                    if let (Some(rec), Some(l)) = (presenter.switch_to(meta), log.as_mut()) {
                        l.line(&rec, false);
                    }
                }
                None if ended.is_some() => break,
                None => underflow = true,
            }
        }
        // Cadencé, amorçage identique au chemin fenêtre : l'état suivant est attendu AVANT la
        // première présentation (les premiers états construisent les encodeurs RaptorQ).
        if o.paced && n == 0 && next.is_none() && ended.is_none() {
            handle(
                pipeline.next_timeout(STATE_TIMEOUT),
                &mut next,
                &mut ended,
                &mut index,
                &mut raw,
                true,
            )?;
        }
        // Cadencé : on attend l'instant visé en temps réel (le pré-calcul travaille au rythme
        // d'une vraie diffusion), mais l'instant retenu est l'instant visé : le retard de réveil
        // du fil (granularité de l'ordonnanceur Windows) n'est pas un rafraîchissement manqué
        // d'écran. Seules les présentations faute d'état prêt prolongent un état.
        let acquire = match target {
            None => *base.insert((platform.now_ns)()),
            Some(t) => {
                if o.paced {
                    wait_until(platform.now_ns, t);
                }
                t
            }
        };
        presenter.on_present(acquire, underflow);
        if t_first.is_none() {
            t_first = Some(acquire);
            if let Some(l) = log.as_mut() {
                l.line(
                    &serde_json::json!({
                        "type": "first_present",
                        "present": 0,
                        "t_acquired_ns": acquire,
                        "seq": presenter.current_seq(),
                        "nature": NATURE,
                    }),
                    true,
                );
            }
        }
        n += 1;
    }
    if let (Some(rec), Some(l)) = (presenter.finish(), log.as_mut()) {
        l.line(&rec, false);
    }
    let priority = pipeline.priority_raised();
    drop(pipeline);
    index.flush().map_err(|e| format!("states.jsonl : {e}"))?;
    drop(index);
    if let Some(mut w) = raw.take() {
        w.flush().map_err(|e| format!("states.raw : {e}"))?;
    }
    let presents = presenter.summary();
    let mut out = OffscreenOutcome {
        nature: NATURE,
        txlog_format: FF1_TXLOG_FORMAT,
        screen: (o.width, o.height),
        hz: o.hz,
        hold: s.hold,
        nominal_states_per_s: o.hz / f64::from(s.hold),
        paced: o.paced,
        emission: info,
        end_reason: ended,
        presents,
        states_indexed: shas.len() as u64,
        raw_bytes,
        stream_sha256: hex(&stream.finalize()),
        wall_s: wall.elapsed().as_secs_f64(),
        precalc_priority_raised: priority,
        warnings,
        files: OffscreenFiles {
            dir: o.dir.display().to_string(),
            index: index_path.display().to_string(),
            raw: raw_path.as_ref().map(|p| p.display().to_string()),
            summary: summary_path.display().to_string(),
        },
        txlog: None,
        verify: None,
    };
    if let Some(l) = log.take() {
        out.txlog = Some(l.finish(&serde_json::json!({
            "type": "end",
            "nature": NATURE,
            "end_reason": out.end_reason,
            "presents": out.presents,
            "stream_sha256": out.stream_sha256,
        })));
    }
    if o.verify {
        out.verify = Some(verify(
            file,
            s,
            &framing,
            config,
            counter0,
            &shas,
            raw_path.as_deref(),
        )?);
    }
    std::fs::write(
        &summary_path,
        serde_json::to_vec_pretty(&out).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("{} : {e}", summary_path.display()))?;
    Ok(out)
}

/// Rendu de référence direct (voir la documentation du module) et comparaison.
pub fn verify(
    file: &Path,
    s: &FastSettings,
    framing: &Framing,
    config: FastConfig,
    counter0: u32,
    shas: &[String],
    raw_path: Option<&Path>,
) -> Result<VerifyOutcome, String> {
    let t0 = Instant::now();
    let (mut producer, mut renderer) =
        producer_and_renderer(open_session(file)?, framing, s.codes, config, counter0)
            .map_err(|e| format!("référence : {e}"))?;
    let tag = producer.tag();
    let flags = renderer.flags();
    renderer.set_parallel(false);
    let first = framing.first_format();
    let len = usize::from(first.width) * usize::from(first.height);
    let mut raw = match raw_path {
        Some(p) => Some(File::open(p).map_err(|e| format!("{} : {e}", p.display()))?),
        None => None,
    };
    let mut stored = vec![0u8; if raw.is_some() { len } else { 0 }];
    let decided = match framing {
        Framing::Single(f) => Ff1CodeSet::Decided.symbols_per_block(f.code).is_some(),
        Framing::Mixed { program, .. } => program
            .types()
            .all(|t| Ff1CodeSet::Decided.symbols_per_block(t.code).is_some()),
    };
    let mut v = VerifyOutcome {
        reference: "nouvelle session + Ff1StateProducer + Ff1Geometry + Ff1Renderer séquentiel \
                    (vq_fast::ff1::render_state pour les premiers états)",
        ..VerifyOutcome::default()
    };
    for (seq, sha) in shas.iter().enumerate() {
        if producer.carousel().finished() {
            return Err(format!("référence : émission finie avant l'état {seq}"));
        }
        let st = producer
            .next_state()
            .map_err(|e| format!("référence, état {seq} : {e}"))?;
        let (counter, kind, format) = (st.counter, st.kind, st.format);
        let refs = st.payload_refs();
        let img = renderer
            .render_typed(kind, counter, &refs)
            .map_err(|e| format!("référence, état {seq} : {e}"))?;
        if decided && (seq as u64) < ONE_SHOT_STATES {
            // Bandeau de l'état : format de SON type, drapeaux de la session.
            let header = Ff1Header {
                format,
                flags,
                counter,
                tag,
            };
            let one = vq_ff1::render_state(&header, &refs)
                .map_err(|e| format!("référence, état {seq} : {e}"))?;
            v.one_shot_states += 1;
            if one != img {
                v.one_shot_differing += 1;
            }
        }
        v.sha256_compared += 1;
        let sha_ok = hex(&Sha256::digest(img)) == *sha;
        if !sha_ok {
            v.sha256_mismatches += 1;
        }
        if let Some(f) = raw.as_mut() {
            f.read_exact(&mut stored)
                .map_err(|e| format!("states.raw, état {seq} : {e}"))?;
            let diff = stored
                .iter()
                .zip(img.iter())
                .filter(|(a, b)| a != b)
                .count() as u64;
            v.bytes_compared += len as u64;
            v.bytes_differing += diff;
            if diff > 0 {
                v.states_differing += 1;
            }
        } else if !sha_ok {
            v.states_differing += 1;
        }
        v.states += 1;
    }
    v.wall_s = t0.elapsed().as_secs_f64();
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::cadence::{TxSoftware, TxThread};
    use crate::runtime::fast_settings::{
        OffscreenSettings, DEFAULT_EPSILON, DEFAULT_HOLD, DEFAULT_HZ,
    };

    /// Horloge factice constante (MIG-8b) : tout instant lu par le runtime vaut cette valeur.
    const FAKE_NS: u64 = 5_000_000_000;

    fn fake_now() -> u64 {
        FAKE_NS
    }

    fn fake_frequency() -> Option<u64> {
        Some(1234)
    }

    /// Crochet qui ne relève rien : sous Windows, le crochet de l'application rendrait vrai.
    fn fake_hook(_: TxThread) -> bool {
        false
    }

    fn fake_platform() -> TxPlatform {
        TxPlatform {
            now_ns: fake_now,
            frequency_hz: fake_frequency,
            clock_label: "test",
            on_thread_start: fake_hook,
            software: TxSoftware {
                name: "hôte de test",
                version: "9.8.7",
            },
        }
    }

    fn settings(dir: &Path) -> FastSettings {
        FastSettings {
            code: 1,
            codes: Ff1CodeSet::Decided,
            hold: DEFAULT_HOLD,
            epsilon: DEFAULT_EPSILON,
            rho: 0.0,
            window: None,
            module: 8,
            cell: 2,
            program: None,
            single_type_program: None,
            max_states: Some(5),
            max_seconds: None,
            looped: true,
            initial_counter: Some(7),
            render_threads: 2,
            offscreen: Some(OffscreenSettings {
                dir: dir.join("tx"),
                width: 1280,
                height: 800,
                hz: DEFAULT_HZ,
                store: Store::Hashes,
                max_raw_bytes: 0,
                paced: false,
                verify: false,
            }),
        }
    }

    /// Chemin hors écran FF1 avec une plateforme factice : l'ancre `t_ns_ref`, le libellé
    /// `clock` et l'objet `software` de la ligne `start`, l'origine de l'horloge simulée (`t_acquired_ns` de `first_present`), le
    /// `t_ready_ns` de chaque ligne `state` et `precalc_priority_raised` viennent de la valeur
    /// injectée, pas de l'horloge ni du crochet de l'application.
    #[test]
    fn offscreen_ff1_reads_only_the_injected_platform() {
        let dir = std::env::temp_dir().join(format!("vq-fastoff-plat-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("source.bin");
        let data: Vec<u8> = (0..300_000u32)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 11) as u8)
            .collect();
        std::fs::write(&file, data).unwrap();
        let log = dir.join("txlog.jsonl");
        let target = TxLogTarget::new(log.clone(), crate::runtime::txlog::DEFAULT_MAX_MB);
        let out = run(&file, &settings(&dir), Some(&target), fake_platform()).unwrap();
        assert_eq!(out.states_indexed, 5);
        assert!(!out.precalc_priority_raised);
        let lines: Vec<serde_json::Value> = std::fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines[0]["type"], "start");
        assert_eq!(lines[0]["t_ns_ref"], FAKE_NS);
        assert_eq!(lines[0]["clock"], "test");
        assert_eq!(lines[0]["software"]["name"], "hôte de test");
        assert_eq!(lines[0]["software"]["version"], "9.8.7");
        assert_eq!(lines[1]["type"], "first_present");
        assert_eq!(lines[1]["t_acquired_ns"], FAKE_NS);
        let states: Vec<&serde_json::Value> =
            lines.iter().filter(|l| l["type"] == "state").collect();
        assert_eq!(states.len(), 5);
        assert!(
            states.iter().all(|l| l["t_ready_ns"] == FAKE_NS),
            "{states:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
