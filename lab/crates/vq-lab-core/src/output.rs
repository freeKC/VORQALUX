//! Écriture des résultats d'analyse : `report.json`, CSV, `summary.txt` (METRIQUES.md §6).

use std::fmt::Write as _;
use std::io::Write;
use std::path::Path;

use crate::analyze::AnalysisReport;
use crate::error::LabResult;

fn num(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.6}")
    } else {
        String::new()
    }
}

fn opt(x: Option<f64>) -> String {
    x.map_or(String::new(), num)
}

fn csv_text(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Écrit tous les fichiers de résultats dans `dir`.
pub fn write_report(report: &AnalysisReport, dir: &Path) -> LabResult<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(
        dir.join("report.json"),
        serde_json::to_string_pretty(report)?,
    )?;

    let mut f = std::io::BufWriter::new(std::fs::File::create(dir.join("conditions.csv"))?);
    let mut header_written = false;
    for c in &report.conditions {
        let cols = condition_columns(report, c);
        if !header_written {
            let names: Vec<&str> = cols.iter().map(|(k, _)| *k).collect();
            writeln!(f, "{}", names.join(","))?;
            header_written = true;
        }
        let vals: Vec<String> = cols.into_iter().map(|(_, v)| v).collect();
        writeln!(f, "{}", vals.join(","))?;
    }
    if !header_written {
        writeln!(f, "{}", CONTEXT_COLUMNS.join(","))?;
    }
    f.flush()?;

    let mut f = std::io::BufWriter::new(std::fs::File::create(dir.join("frames.csv"))?);
    writeln!(
        f,
        "index,sensor_timestamp_ns,exposure_ns,iso,dropped_before,locked,markers,rms_px,scale,\
         header_top,header_bottom,foreign_headers,ruler_rows,clean_row_fraction,\
         identified_by_previous,groups,note"
    )?;
    for fr in &report.frames {
        let hdr = |h: Option<(u16, u32)>| h.map_or(String::new(), |(c, s)| format!("{c}:{s}"));
        let groups: Vec<String> = fr
            .groups
            .iter()
            .map(|(c, s, n)| format!("{c}:{s}:{n}"))
            .collect();
        writeln!(
            f,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            fr.index,
            fr.sensor_timestamp_ns
                .map_or(String::new(), |v| v.to_string()),
            fr.exposure_ns.map_or(String::new(), |v| v.to_string()),
            fr.iso.map_or(String::new(), |v| v.to_string()),
            fr.dropped_before.map_or(String::new(), |v| v.to_string()),
            u8::from(fr.locked),
            fr.markers,
            num(fr.rms_px),
            num(fr.scale),
            hdr(fr.header_top),
            hdr(fr.header_bottom),
            fr.foreign_headers,
            fr.ruler_rows,
            num(fr.clean_row_fraction),
            u8::from(fr.identified_by_previous),
            groups.join(" "),
            csv_text(&fr.note),
        )?;
    }
    f.flush()?;

    if report.conditions.iter().any(|c| !c.stages.is_empty()) {
        let mut f = std::io::BufWriter::new(std::fs::File::create(dir.join("stages.csv"))?);
        writeln!(
            f,
            "{},cond,label,modulation,decoder,cell_px,stage,feature_cells,feature_px,symbols_per_state,\
             nominal_amplitude,symbols_observed,symbol_errors,ser,bits_observed,bit_errors,ber,\
             mi_plugin_bits,mi_bits,amplitude,noise_std,snr_db,gain,brut_affiche_bit_s,\
             brut_recu_correct_bit_s,information_bit_s",
            CONTEXT_COLUMNS.join(",")
        )?;
        let ctx = context_values(report).join(",");
        for c in &report.conditions {
            for s in &c.stages {
                writeln!(
                    f,
                    "{ctx},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                    c.index,
                    csv_text(&c.label),
                    c.modulation,
                    c.decoder,
                    c.cell_px,
                    s.name,
                    s.feature_cells,
                    s.feature_px,
                    s.symbols_per_state,
                    opt(s.nominal_amplitude),
                    s.symbols_observed,
                    s.symbol_errors,
                    num(s.ser),
                    s.bits_observed,
                    s.bit_errors,
                    num(s.ber),
                    num(s.mi_plugin_bits),
                    num(s.mi_bits),
                    num(s.amplitude),
                    num(s.noise_std),
                    num(s.snr_db),
                    num(s.gain),
                    num(s.brut_affiche_bit_s),
                    num(s.brut_recu_correct_bit_s),
                    num(s.information_bit_s),
                )?;
            }
        }
        f.flush()?;
    }

    let mut f = std::io::BufWriter::new(std::fs::File::create(dir.join("transfer.csv"))?);
    writeln!(
        f,
        "cond,label,ch,level,code,data_mean,data_std,resid_std,pilot_mean,pilot_std,n"
    )?;
    for c in &report.conditions {
        for s in &c.transfer {
            writeln!(
                f,
                "{},{},{},{},{},{},{},{},{},{},{}",
                c.index,
                csv_text(&c.label),
                s.ch,
                s.level,
                s.code,
                num(s.data_mean),
                num(s.data_std),
                num(s.resid_std),
                num(s.pilot_mean),
                num(s.pilot_std),
                s.n
            )?;
        }
    }
    f.flush()?;

    let mut f = std::io::BufWriter::new(std::fs::File::create(dir.join("confusion.csv"))?);
    writeln!(f, "cond,label,sent_level,decided_level,count")?;
    for c in &report.conditions {
        for (a, row) in c.confusion.iter().enumerate() {
            for (b, &n) in row.iter().enumerate() {
                writeln!(f, "{},{},{a},{b},{n}", c.index, csv_text(&c.label))?;
            }
        }
    }
    f.flush()?;

    let mut f = std::io::BufWriter::new(std::fs::File::create(dir.join("error_map.csv"))?);
    writeln!(f, "cond,label,bin_x,bin_y,ser")?;
    for c in &report.conditions {
        for (k, &v) in c.error_map.iter().enumerate() {
            writeln!(
                f,
                "{},{},{},{},{}",
                c.index,
                csv_text(&c.label),
                k % 16,
                k / 16,
                num(v)
            )?;
        }
    }
    f.flush()?;

    let mut f = std::io::BufWriter::new(std::fs::File::create(dir.join("ramp.csv"))?);
    writeln!(f, "cond,label,entry,r,g,b,mean_y,std_y")?;
    for c in &report.conditions {
        for (k, &(r, g, b, m, s)) in c.ramp.iter().enumerate() {
            writeln!(
                f,
                "{},{},{k},{r},{g},{b},{},{}",
                c.index,
                csv_text(&c.label),
                num(m),
                num(s)
            )?;
        }
    }
    f.flush()?;

    if !report.step_rows.is_empty() {
        let mut f = std::io::BufWriter::new(std::fs::File::create(dir.join("step_rows.csv"))?);
        writeln!(
            f,
            "frame,cy,sensor_row,state_parity,purity,predicted,measured"
        )?;
        for r in &report.step_rows {
            writeln!(
                f,
                "{},{},{},{},{},{},{}",
                r.frame, r.cy, r.sensor_row, r.state, r.purity, r.predicted, r.measured
            )?;
        }
        f.flush()?;
    }
    std::fs::write(dir.join("summary.txt"), summary(report))?;
    Ok(())
}

/// Colonnes de contexte en tête de chaque CSV de résultats : une ligne extraite ou concaténée
/// garde le mode de recalage (`truth` = borne haute utilisant la vérité terrain), l'égalisation,
/// la pureté, la fenêtre et l'étiquette de campagne.
pub const CONTEXT_COLUMNS: [&str; 6] = ["campaign_tag", "align", "eq", "purity", "window", "txlog"];

/// Valeurs des colonnes de contexte.
pub fn context_values(r: &AnalysisReport) -> Vec<String> {
    vec![
        r.campaign_tag.clone(),
        serde_json::to_value(r.align)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default(),
        r.eq.clone(),
        format!("{:.3}", r.purity),
        format!("{:.3}", r.window),
        u8::from(r.tx_log_used).to_string(),
    ]
}

/// Colonnes de `conditions.csv` (nom, valeur) pour une condition.
pub fn condition_columns(
    r: &AnalysisReport,
    c: &crate::analyze::CondReport,
) -> Vec<(&'static str, String)> {
    let t = &c.throughput;
    let mut v: Vec<(&'static str, String)> = CONTEXT_COLUMNS
        .iter()
        .copied()
        .zip(context_values(r))
        .collect();
    let cd = c.coded.as_ref();
    let int = |x: Option<i64>| x.map_or(String::new(), |v| v.to_string());
    v.extend([
        ("index", c.index.to_string()),
        ("label", csv_text(&c.label)),
        ("modulation", c.modulation.clone()),
        ("decoder", c.decoder.clone()),
        ("cell_px", c.cell_px.to_string()),
        ("levels", c.levels.to_string()),
        ("channels", format!("{:?}", c.channels)),
        ("hold", c.hold.to_string()),
        ("states_per_s", num(c.states_per_s)),
        ("bits_per_state", c.bits_per_state.to_string()),
        ("frames", c.frames.to_string()),
        ("observations", c.observations.to_string()),
        ("states_in_schedule", c.states_in_schedule.to_string()),
        ("states_displayed", c.states_displayed.to_string()),
        ("tours", c.tours.to_string()),
        ("states_seen", c.states_seen.to_string()),
        ("states_unique_seen", c.states_unique_seen.to_string()),
        ("states_clean", c.states_clean.to_string()),
        ("fraction_states_clean", num(c.fraction_states_clean)),
        ("duration_s", num(c.duration_s)),
        ("duration_nominal_s", num(c.duration_nominal_s)),
        ("duration_obs_s", opt(c.duration_obs_s)),
        ("duration_suspect", u8::from(c.duration_suspect).to_string()),
        ("tx_refresh_ratio", opt(c.tx_refresh_ratio)),
        (
            "tx_prolonged_states",
            c.tx_prolonged.map_or(String::new(), |(p, _)| p.to_string()),
        ),
        ("exposure_ns_min", int(c.exposure_ns.map(|e| e.0))),
        ("exposure_ns_median", int(c.exposure_ns.map(|e| e.1))),
        ("exposure_ns_max", int(c.exposure_ns.map(|e| e.2))),
        ("iso_min", int(c.iso.map(|e| e.0))),
        ("iso_max", int(c.iso.map(|e| e.1))),
        ("clean_row_fraction", num(c.clean_row_fraction)),
        ("symbols_observed", c.symbols_observed.to_string()),
        ("ser", num(c.ser)),
        ("bits_observed", c.bits_observed.to_string()),
        ("ber", num(c.ber)),
        ("mi_plugin_bits", num(c.mi_plugin_bits)),
        ("mi_bits", num(c.mi_bits)),
        ("discernible_levels", num(c.discernible_levels)),
        ("brut_affiche_bit_s", num(t.brut_affiche_bit_s)),
        ("brut_recu_correct_bit_s", num(t.brut_recu_correct_bit_s)),
        ("information_bit_s", num(t.information_bit_s)),
        ("corrige_octet_s", opt(t.corrige_octet_s)),
        (
            "corrige_avec_doublons_octet_s",
            opt(t.corrige_avec_doublons_octet_s),
        ),
        ("nouveaux", t.nouveaux.to_string()),
        ("doublons", t.doublons.to_string()),
        ("nouveaux_par_s", num(t.nouveaux_par_s)),
        ("doublons_par_s", num(t.doublons_par_s)),
        ("utile_final_octet_s", opt(t.utile_final_octet_s)),
        (
            "blocks_displayed",
            cd.map_or(String::new(), |d| d.blocks_displayed.to_string()),
        ),
        (
            "blocks_unique_verified",
            cd.map_or(String::new(), |d| d.unique_verified.to_string()),
        ),
        (
            "verified_fraction_ci95_lo",
            cd.map_or(String::new(), |d| num(d.verified_fraction_ci95.0)),
        ),
        (
            "verified_fraction_ci95_hi",
            cd.map_or(String::new(), |d| num(d.verified_fraction_ci95.1)),
        ),
        (
            "state_clusters",
            cd.map_or(String::new(), |d| d.state_clusters.to_string()),
        ),
        ("n_eff", cd.map_or(String::new(), |d| num(d.n_eff))),
        (
            "verified_fraction_cluster_ci95_lo",
            cd.map_or(String::new(), |d| num(d.verified_fraction_cluster_ci95.0)),
        ),
        (
            "verified_fraction_cluster_ci95_hi",
            cd.map_or(String::new(), |d| num(d.verified_fraction_cluster_ci95.1)),
        ),
        ("m_eff", cd.map_or(String::new(), |d| num(d.m_eff))),
        (
            "verified_fraction_states_ci95_lo",
            cd.map_or(String::new(), |d| num(d.verified_fraction_states_ci95.0)),
        ),
        (
            "verified_fraction_states_ci95_hi",
            cd.map_or(String::new(), |d| num(d.verified_fraction_states_ci95.1)),
        ),
        ("align_score", num(c.align_score)),
        ("align_shift_px", num(c.align_shift_px)),
    ]);
    v
}

/// Seuil du garde-fou de pureté (écart moyen |mesuré − prédit| des rangées pures d'un échelon).
pub const STEP_GUARD: f64 = 0.10;

/// Version abrégée d'un résultat d'étalonnage (sans les cartes spatiales).
fn compact_calibration(v: &serde_json::Value) -> String {
    let mut v = v.clone();
    if let Some(levels) = v.get_mut("levels").and_then(|l| l.as_array_mut()) {
        for l in levels.iter_mut() {
            if let Some(o) = l.as_object_mut() {
                o.remove("bin_means");
            }
        }
    }
    v.to_string()
}

/// Résumé texte.
pub fn summary(r: &AnalysisReport) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "VORQALUX Optical Lab — {} — campagne « {} »",
        r.tool, r.campaign
    );
    let _ = writeln!(
        s,
        "écran {}×{} à {:.3} Hz ; étiquette {} ; recalage {:?}{} ; égalisation {} ; pureté ≥ {:.2} ; fenêtre {:.2}",
        r.screen.0,
        r.screen.1,
        r.refresh_hz,
        r.campaign_tag,
        r.align,
        if r.align == crate::analyze::AlignMode::Truth {
            " (BORNE HAUTE : vérité terrain)"
        } else {
            ""
        },
        r.eq,
        r.purity,
        r.window
    );
    let _ = writeln!(
        s,
        "images : {} analysées, {} verrouillées, {} identifiées ; pertes déclarées {} ; durée {}",
        r.frames_analyzed,
        r.frames_locked,
        r.frames_identified,
        r.dropped_frames,
        r.capture_span_s
            .map_or("inconnue".into(), |d| format!("{d:.2} s"))
    );
    let absent: Vec<String> = r
        .conditions
        .iter()
        .filter(|c| c.observations == 0)
        .map(|c| c.label.clone())
        .collect();
    if !absent.is_empty() {
        let _ = writeln!(s, "conditions absentes de ce jeu : {}", absent.join(", "));
    }
    // Garde-fou de la pureté des règles : sur un échelon temporel, une rangée jugée pure doit
    // valoir 0 ou 1 ; un écart moyen notable signale une pureté surestimée (FORMAT.md §4.2).
    // Seuil grossier STEP_GUARD : la normalisation par la rampe (vignettage, voile) laisse déjà
    // ≈ 0,06 d'écart en simulation `typical` sans aucun mélange ; le piège « pose > état » de la
    // relecture donnait 0,24.
    for c in &r.conditions {
        let Some(cal) = &c.calibration else { continue };
        if cal["kind"] != "temporal_step" {
            continue;
        }
        let dev = cal["mean_abs_dev_pure_rows"].as_f64();
        let _ = writeln!(
            s,
            "garde-fou pureté [{}] : |mesuré − prédit| moyen des rangées pures = {}{}",
            c.label,
            dev.map_or("sans objet (aucune rangée pure)".into(), |d| format!(
                "{d:.4}"
            )),
            if dev.is_some_and(|d| d > STEP_GUARD) {
                " — ATTENTION : pureté surestimée ou temps de réponse de l'écran, SER et \
                 information douteux"
            } else {
                ""
            }
        );
    }
    if !r.warnings.is_empty() {
        let _ = writeln!(s, "AVERTISSEMENTS :");
        for w in &r.warnings {
            let _ = writeln!(s, "  - {w}");
        }
    }
    for c in r.conditions.iter().filter(|c| c.observations > 0) {
        let _ = writeln!(s);
        let _ = writeln!(
            s,
            "[{}] {} — {} (démodulateur {}) c={} px, L={}, {:?}, tenue {}, {:.2} états/s",
            c.index,
            c.label,
            c.modulation,
            c.decoder,
            c.cell_px,
            c.levels,
            c.channels,
            c.hold,
            c.states_per_s
        );
        let _ = writeln!(
            s,
            "    images {} ; observations {} ; tours {} ; états affichés {} / vus {} / propres {} ({:.1} %) ; rangées propres {:.1} %",
            c.frames,
            c.observations,
            c.tours,
            c.states_displayed,
            c.states_seen,
            c.states_clean,
            100.0 * c.fraction_states_clean,
            100.0 * c.clean_row_fraction
        );
        let _ = writeln!(
            s,
            "    durée {:.3} s (nominale {:.3} s, observée {}{}){}",
            c.duration_s,
            c.duration_nominal_s,
            c.duration_obs_s
                .map_or("inconnue".into(), |d| format!("{d:.3} s")),
            if c.duration_suspect {
                " — ÉCART"
            } else {
                ""
            },
            c.tx_refresh_ratio
                .map_or(String::new(), |x| format!(" ; journal émetteur × {x:.4}"))
        );
        if let Some(cal) = &c.calibration {
            let _ = writeln!(s, "    étalonnage : {}", compact_calibration(cal));
            if c.discernible_levels.is_finite() {
                let _ = writeln!(
                    s,
                    "    niveaux discernables (3σ) : {:.1}",
                    c.discernible_levels
                );
            }
            continue;
        }
        let _ = writeln!(
            s,
            "    SER {:.3e} ; BER {:.3e} ; I = {:.3} bit/symbole (plug-in {:.3}) ; niveaux discernables {:.1} ; recalage score {:.2}, décalage {:.2} px",
            c.ser, c.ber, c.mi_bits, c.mi_plugin_bits, c.discernible_levels, c.align_score, c.align_shift_px
        );
        let t = &c.throughput;
        let kio = |b: f64| b / 1024.0;
        for st in &c.stages {
            let _ = writeln!(
                s,
                "    étage {:<3} blocs {:>3} px : SER {:.3e} ; I = {:.3} bit ; amplitude {:.4} (gain {:.2}) ; bruit {:.4} ; RSB {:.1} dB ; information {:.1} Kio/s sur {:.1} affichés",
                st.name,
                st.feature_px,
                st.ser,
                st.mi_bits,
                st.amplitude,
                st.gain,
                st.noise_std,
                st.snr_db,
                kio(st.information_bit_s / 8.0),
                kio(st.brut_affiche_bit_s / 8.0)
            );
        }
        let _ = writeln!(
            s,
            "    brut_affiche {:.1} Kio/s ; brut_recu_correct {:.1} Kio/s ; information {:.1} Kio/s",
            kio(t.brut_affiche_bit_s / 8.0),
            kio(t.brut_recu_correct_bit_s / 8.0),
            kio(t.information_bit_s / 8.0)
        );
        match (t.corrige_octet_s, t.utile_final_octet_s) {
            (Some(cr), Some(u)) => {
                let _ = writeln!(
                    s,
                    "    corrige {:.1} Kio/s (avec doublons {:.1}) ; nouveaux {} ({:.1}/s) ; doublons {} ({:.1}/s) ; utile_final {:.1} Kio/s",
                    kio(cr),
                    kio(t.corrige_avec_doublons_octet_s.unwrap_or(f64::NAN)),
                    t.nouveaux,
                    t.nouveaux_par_s,
                    t.doublons,
                    t.doublons_par_s,
                    kio(u)
                );
                if let Some(cd) = &c.coded {
                    let _ = writeln!(
                        s,
                        "    blocs RS({},{}) : vérifiés {} (uniques {} sur {} affichés, IC95 conservateur par états [{:.3} ; {:.3}] (m_eff {:.1}), par blocs [{:.3} ; {:.3}], par grappes de Kish [{:.3} ; {:.3}] ({} états, n_eff {:.1}) ; distincts sur la capture {}), CRC faux {}, RS en échec {}, effacements {}, non vus {}, FAUX POSITIFS {}",
                        cd.rs_n, cd.rs_k, cd.verified, cd.unique_verified, cd.blocks_displayed,
                        cd.verified_fraction_states_ci95.0, cd.verified_fraction_states_ci95.1,
                        cd.m_eff,
                        cd.verified_fraction_ci95.0, cd.verified_fraction_ci95.1,
                        cd.verified_fraction_cluster_ci95.0, cd.verified_fraction_cluster_ci95.1,
                        cd.state_clusters, cd.n_eff,
                        cd.unique_verified_capture, cd.crc_failed, cd.rs_failed,
                        cd.too_many_erasures, cd.unobserved, cd.false_positive
                    );
                }
            }
            _ => {
                let _ = writeln!(
                    s,
                    "    non codé : corrige et utile_final sans objet ; états nouveaux {} ; doublons {}",
                    t.nouveaux, t.doublons
                );
            }
        }
        if !c.notes.is_empty() {
            let _ = writeln!(s, "    remarques : {:?}", c.notes);
        }
    }
    s
}

/// Écrit une image PNG 8 bits (niveaux de gris si `channels == 1`, RVB si 3, RVBA si 4).
pub fn write_png(
    path: &Path,
    width: u32,
    height: u32,
    channels: usize,
    data: &[u8],
) -> LabResult<()> {
    let file = std::fs::File::create(path)?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    enc.set_color(match channels {
        1 => png::ColorType::Grayscale,
        3 => png::ColorType::Rgb,
        _ => png::ColorType::Rgba,
    });
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc
        .write_header()
        .map_err(|e| crate::error::LabError::Png(e.to_string()))?;
    w.write_image_data(data)
        .map_err(|e| crate::error::LabError::Png(e.to_string()))?;
    w.finish()
        .map_err(|e| crate::error::LabError::Png(e.to_string()))?;
    Ok(())
}
