#!/usr/bin/env python3
"""Lot « résonance » - modèle temporel exact écran → caméra (CALCULÉ).

Modèle (research/lab/docs/RESONANCE.md §2) :
  - Écran : une voie change d'état toutes les T_s = tenue / f_affichage secondes. Pour une
    rangée de tuiles, la transition n commence à b_n = n·T_s + d (d : retard du balayage de
    l'écran pour cette rangée) et suit une rampe linéaire de durée τ (temps de réponse de la
    dalle ; τ = 0 : transition instantanée). SUPPOSÉ : τ et d ne sont pas mesurés.
  - Caméra : image k, pose [s_k, s_k + E] avec s_k = φ + k·T_c + c (c : retard de lecture de
    l'obturateur déroulant pour la rangée, au plus SENSOR_ROLLING_SHUTTER_SKEW = 6,54 ms
    MESURÉ sur toute l'image).
  - Seul δ = c − d compte pour une rangée : on le note « décalage de rangée ».
  - Une image mélange les états : w_n = part de la lumière intégrée venant de l'état n. L'état
    majoritaire m est décidé si la contamination α = 1 − w_m ≤ α_max (tolérance du
    démodulateur à une pose mixte, SUPPOSÉE et balayée ; α_max = 0 : pose « propre » stricte).

Usage : python -I research/lab/tools/resonance/timing_model.py   (sorties dans out/timing_*.txt|csv)
"""
import math
import os
import sys
from fractions import Fraction

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import EXPOSURE_S, READOUT_SKEW_S, ensure_out  # noqa: E402

MS = 1e-3


# --------------------------------------------------------------------------- noyau

def ramp_primitive(x, tau):
    """∫_{-∞}^{x} r(u) du avec r(u) = clamp(u/τ, 0, 1) (échelon si τ = 0)."""
    if x <= 0.0:
        return 0.0
    if tau <= 0.0:
        return x
    if x < tau:
        return x * x / (2.0 * tau)
    return x - tau / 2.0


def state_weights(s, exposure, t_state, delay, tau):
    """Poids {n: w_n} des états dans la pose [s, s+E] (somme = 1)."""
    n0 = math.floor((s - delay - tau) / t_state) - 1
    n1 = math.floor((s + exposure - delay) / t_state) + 1
    out = {}

    def present_integral(n):
        # ∫_s^{s+E} [r(t - b_n) - r(t - b_{n+1})] dt
        bn = n * t_state + delay
        bn1 = (n + 1) * t_state + delay
        a = ramp_primitive(s + exposure - bn, tau) - ramp_primitive(s - bn, tau)
        b = ramp_primitive(s + exposure - bn1, tau) - ramp_primitive(s - bn1, tau)
        return a - b

    for n in range(n0, n1 + 1):
        w = present_integral(n) / exposure
        if w > 1e-12:
            out[n] = w
    return out


def frame_decision(s, exposure, t_state, delay, tau, alpha_max):
    """(état majoritaire, contamination, décodable ?) pour une pose."""
    w = state_weights(s, exposure, t_state, delay, tau)
    m = max(w, key=w.get)
    alpha = max(0.0, 1.0 - w[m])
    # Tolérance 1e-9 (et non 1e-12) : sur un horizon long (rapport non rationnel, 7 200 images),
    # les poids sont des différences d'instants de l'ordre de 240 s et α d'une pose propre vaut
    # jusqu'à ~1e-12 par simple arrondi ; avec α_max = 0, un tiers des poses propres étaient
    # déclarées mélangées (constaté le 2026-12-02 : 74,97 Hz, 30 i/s, E = 8,796 ms → 55 % de poses
    # propres au lieu de 92 %).
    return m, alpha, alpha <= alpha_max + 1e-9


def pattern_horizon(t_state, t_frame, max_frames=2400):
    """Nombre d'images couvrant exactement un motif (rapport rationnel simple) ou un horizon
    long (rapport quelconque : la phase balaye alors d'elle-même)."""
    r = Fraction(t_state / t_frame).limit_denominator(64)
    if abs(float(r) - t_state / t_frame) < 1e-9:
        # T_s / T_c = p/q → motif de q états = p images
        return r.numerator, r.denominator, True
    return max_frames, None, False


def capture_stats(phi, t_state, t_frame, exposure, tau, alpha_max, delay=0.0, frames=None):
    """Statistiques d'une rangée à la phase φ : part des images décodables et, pour chaque état
    d'une fenêtre d'un motif, nombre d'images qui le décodent."""
    p, q, exact = pattern_horizon(t_state, t_frame)
    if not exact and frames is not None:
        p = frames
    # Images sur trois motifs ; on évalue les images et les états du motif central, que les
    # images des motifs voisins peuvent aussi décoder (pose commencée avant l'état).
    counts = {}
    ok_frames = 0
    for k in range(3 * p):
        s = phi + k * t_frame
        m, alpha, ok = frame_decision(s, exposure, t_state, delay, tau, alpha_max)
        if p <= k < 2 * p:
            ok_frames += ok
        if ok:
            counts[m] = counts.get(m, 0) + 1
    lo = math.ceil((phi + p * t_frame - delay) / t_state - 1e-12)
    if exact:
        hi = lo + q
    else:
        hi = math.floor((phi + 2 * p * t_frame - delay) / t_state)
    states = list(range(lo, hi))
    caps = [counts.get(n, 0) for n in states]
    return {
        "frame_ok": ok_frames / p,
        "states": len(states),
        "captured": sum(1 for c in caps if c > 0) / max(1, len(states)),
        "min_caps": min(caps) if caps else 0,
        "mean_caps": sum(caps) / max(1, len(caps)),
        "per_state": dict(zip(states, caps)),
    }


def phase_sweep(t_state, t_frame, exposure, tau, alpha_max, delay=0.0, steps=600):
    """Balaye φ sur une période image. Renvoie fractions de phases et largeur défavorable."""
    frames, q, exact = pattern_horizon(t_state, t_frame)
    if not exact:
        st = capture_stats(0.0, t_state, t_frame, exposure, tau, alpha_max, delay, frames=frames)
        return {"exact": False, "lost_phase_frac": None, "state_capture_mean": st["captured"],
                "frame_ok_mean": st["frame_ok"], "min_caps_worst": st["min_caps"],
                "mean_caps": st["mean_caps"], "bad_width_s": None, "phase_period_s": None}
    lost = 0
    cap_sum = 0.0
    ok_sum = 0.0
    worst = 10 ** 9
    caps_sum = 0.0
    for i in range(steps):
        phi = (i + 0.5) / steps * t_frame
        st = capture_stats(phi, t_state, t_frame, exposure, tau, alpha_max, delay)
        lost += st["captured"] < 1.0
        cap_sum += st["captured"]
        ok_sum += st["frame_ok"]
        caps_sum += st["mean_caps"]
        worst = min(worst, st["min_caps"])
    # Période de phase utile : gcd(T_s, T_c) = T_c / q pour T_s/T_c = p/q.
    period = t_frame / q
    return {
        "exact": True,
        "lost_phase_frac": lost / steps,
        "state_capture_mean": cap_sum / steps,
        "frame_ok_mean": ok_sum / steps,
        "min_caps_worst": worst,
        "mean_caps": caps_sum / steps,
        "bad_width_s": lost / steps * period,
        "phase_period_s": period,
    }


def guaranteed_condition(t_state, t_frame, exposure, tau, alpha_max=0.0, captures=1):
    """Condition suffisante (CALCULÉ) pour que TOUT état ait au moins `captures` poses
    décodables quelle que soit la phase : la fenêtre des débuts de pose admissibles,
    T_s − τ − E·(1 − 2α), doit contenir `captures` débuts d'image espacés de T_c, soit
    T_s ≥ captures·T_c + τ + E·(1 − 2α). Renvoie la marge (s), positive si satisfaite."""
    return t_state - (captures * t_frame + tau + exposure * (1.0 - 2.0 * alpha_max))


def alpha_threshold(t_state, t_frame, exposure, tau, captures=1):
    """Tolérance de mélange garantissant `captures` poses décidables à toute phase :
    (n·T_c + τ + E − T_s) / (2E), déduite de T_s ≥ n·T_c + τ + E·(1 − 2·α_max). Exacte à τ = 0
    (vérifiée par balayage, test_resonance), suffisante pour τ > 0 ; 0 si la marge est déjà
    positive sans mélange, ∞ si E = 0 et la marge est négative."""
    need = captures * t_frame + tau + exposure - t_state
    if need <= 0:
        return 0.0
    return need / (2.0 * exposure) if exposure > 0 else float("inf")


def max_exposure(t_state, t_frame, tau, alpha_max=0.0, captures=1):
    room = t_state - captures * t_frame - tau
    if room <= 0:
        return 0.0
    return room / max(1e-9, 1.0 - 2.0 * alpha_max)


# --------------------------------------------------------------------------- essai 2

def essai2_signature(exposure, tau, alpha_det, alpha_b, row_offsets, steps=900):
    t_c = 1 / 30.0
    t_d = 6 / 120.0
    t_b = 12 / 120.0
    period = t_c  # décaler φ d'une période image ne fait que renuméroter les images
    out = []
    for i in range(steps):
        phi = (i + 0.5) / steps * period
        loss_d = []
        loss_b = []
        lost_states_d = 0
        n_states_d = 0
        for delta in row_offsets:
            sd = capture_stats(phi, t_d, t_c, exposure, tau, alpha_det, delay=-delta)
            sb = capture_stats(phi, t_b, t_c, exposure, tau, alpha_b, delay=-delta)
            loss_d.append(1 - sd["frame_ok"])
            loss_b.append(1 - sb["frame_ok"])
            lost_states_d += sum(1 for c in sd["per_state"].values() if c == 0)
            n_states_d += len(sd["per_state"])
        out.append((phi, sum(loss_b) / len(loss_b), sum(loss_d) / len(loss_d),
                    lost_states_d / max(1, n_states_d)))
    return out


def classify_signature(lb, ld):
    if ld < 0.05 and lb < 0.02:
        return "calme"
    if lb < 0.02 and ld > 0.05:
        return "détails seuls"
    if lb >= 0.02 and ld > 0.05:
        return "toutes voies"
    return "B seule"


# --------------------------------------------------------------------------- rapports

def main():
    out_dir = ensure_out()
    lines = []

    def say(s=""):
        lines.append(s)
        print(s)

    t_c30 = 1 / 30.0
    E = EXPOSURE_S

    say("# Modèle temporel écran → caméra (CALCULÉ ; paramètres SUPPOSÉS signalés)")
    say()
    say("## 1. Essai 2 : 30 i/s, pose 19,99 ms (MESURÉ), détails 50 ms, B 100 ms")
    say()
    say("### 1.1 Poses strictement propres (α_max = 0), transition instantanée, une rangée")
    for tau_ms in (0.0, 1.0, 2.0, 4.0, 4.5, 6.0):
        sw = phase_sweep(6 / 120, t_c30, E, tau_ms * MS, 0.0)
        say(f"  τ = {tau_ms:3.1f} ms : phases où un état de détail n'a AUCUNE pose propre = "
            f"{100 * sw['lost_phase_frac']:5.1f} % ; états captés (moyenne sur φ) = "
            f"{100 * sw['state_capture_mean']:5.1f} % ; poses propres = {100 * sw['frame_ok_mean']:5.1f} %")
    say("  Lecture : l'hypothèse « ≈ 47 % des phases » exige une pose effective de ≈ 24,5 ms "
        "(E + τ), soit τ ≈ 4,5 ms de réponse de dalle ; avec τ = 0 la part est 20 %.")
    say()
    say("### 1.2 Poses mixtes tolérées (α_max), une rangée, τ = 0")
    say("  α_max | phases avec état de détail perdu | pertes par capture détail (moy. φ) | "
        "largeur des phases à état perdu")
    a_star = alpha_threshold(6 / 120, t_c30, E, 0.0)
    for a in (0.0, 0.05, 0.08, round(a_star + 5e-4, 4), 0.1, 0.167, 0.2, 0.3, 0.35, 0.4, 0.45):
        sw = phase_sweep(6 / 120, t_c30, E, 0.0, a)
        say(f"  {a:5.3f} | {100 * sw['lost_phase_frac']:5.1f} % | {100 * (1 - sw['frame_ok_mean']):5.1f} % | "
            f"{1000 * sw['bad_width_s']:.2f} ms sur une période de phase de "
            f"{1000 * sw['phase_period_s']:.2f} ms")
    say(f"  Lecture : seuil exact α* = (T_c + τ + E − T_s) / (2E) = {a_star:.4f} à τ = 0 "
        f"(T_c = 33,33 ms, E = {1000 * E:.2f} ms, T_s = 50 ms) : dès α_max ≥ α*, aucun état n'est "
        "jamais perdu à 30 i/s / 20 états/s ; avec τ, α*(τ) = (T_c + τ + E − T_s) / (2E) "
        "est suffisant (exact à τ = 0, prudent sinon : la rampe de réponse ne contamine qu'en partie) "
        f"(τ = 2 ms : {alpha_threshold(6 / 120, t_c30, E, 2 * MS):.4f} ; τ = 4,5 ms : "
        f"{alpha_threshold(6 / 120, t_c30, E, 4.5 * MS):.4f}). 1/6 est suffisant à τ = 0 mais "
        "pas le seuil (et ne suffit plus dès τ ≳ 3,3 ms). La seule image « mixte » forte (jusqu'à 50 %) est une capture REDONDANTE "
        "d'un état vu deux fois. Les pertes par capture sont quantifiées : 0 ou 1/3.")
    say()

    say("### 1.3 Signature par voie selon la phase (3 rangées, décalages de rangée SUPPOSÉS)")
    say("  Pour chaque jeu (α_det, α_B, τ, décalages), part des phases φ dans chaque "
        "régime (φ balayée sur une période image), et pertes par capture typiques.")
    configs = [
        (0.30, 0.30, 0.0, (0.0, 0.0, 0.0)),
        (0.30, 0.40, 0.0, (0.0, -1.0 * MS, -2.0 * MS)),
        (0.35, 0.40, 1.0 * MS, (0.0, -1.0 * MS, -2.0 * MS)),
        (0.30, 0.40, 2.0 * MS, (0.0, 1.5 * MS, 3.0 * MS)),
        (0.20, 0.30, 2.0 * MS, (0.0, -2.0 * MS, -4.0 * MS)),
    ]
    sig_csv = ["alpha_det,alpha_b,tau_ms,row_offsets_ms,phi_ms,loss_b,loss_detail,lost_detail_states"]
    for a_d, a_b, tau, offs in configs:
        sig = essai2_signature(E, tau, a_d, a_b, offs)
        reg = {}
        for phi, lb, ld, ls in sig:
            reg.setdefault(classify_signature(lb, ld), []).append((lb, ld, ls))
            sig_csv.append(f"{a_d},{a_b},{tau / MS},{'/'.join(f'{o / MS:g}' for o in offs)},"
                           f"{phi / MS:.3f},{lb:.4f},{ld:.4f},{ls:.4f}")
        desc = "; ".join(
            f"{k} {100 * len(v) / len(sig):4.1f} % des phases (B {100 * sum(x[0] for x in v) / len(v):4.1f} %, "
            f"détail {100 * sum(x[1] for x in v) / len(v):4.1f} %, états perdus {100 * sum(x[2] for x in v) / len(v):3.1f} %)"
            for k, v in sorted(reg.items()))
        say(f"  α_det {a_d:.2f} α_B {a_b:.2f} τ {tau / MS:.1f} ms rangées "
            f"{'/'.join(f'{o / MS:+.1f}' for o in offs)} ms → {desc}")
    with open(os.path.join(out_dir, "timing_essai2_signature.csv"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(sig_csv) + "\n")
    say()

    # --- 1.4 Carte de phase par rangée (CSV) -------------------------------------------------
    pm = ["fps,states_per_s,lane,exposure_ms,tau_ms,alpha_max,row,row_offset_ms,phi_ms,"
          "frame_ok,states_captured,min_captures"]
    row_offsets = (0.0, -1.0 * MS, -2.0 * MS)   # SUPPOSÉ (voir §1.3)
    for fps in (30.0, 60.0):
        t_c = 1 / fps
        for lane, t_s in (("detail", 6 / 120), ("B", 12 / 120)):
            for e in (5 * MS, 10 * MS, E):
                for a in (0.0, 0.3):
                    for j, delta in enumerate(row_offsets):
                        for i in range(120):
                            phi = (i + 0.5) / 120 * t_c
                            st = capture_stats(phi, t_s, t_c, e, 0.0, a, delay=-delta)
                            pm.append(f"{fps:g},{1 / t_s:g},{lane},{e / MS:.2f},0,{a},{j},{delta / MS:g},"
                                      f"{phi / MS:.3f},{st['frame_ok']:.4f},{st['captured']:.4f},{st['min_caps']}")
    with open(os.path.join(out_dir, "timing_phase_map.csv"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(pm) + "\n")
    say("### 1.4 Carte de phase par rangée : out/timing_phase_map.csv (30 et 60 i/s, détails 50 ms et "
        "B 100 ms, E = 5, 10, 20 ms, α_max = 0 et 0,3, trois rangées décalées de 0, −1, −2 ms SUPPOSÉS).")
    for fps in (30.0, 60.0):
        for e in (5 * MS, 10 * MS, E):
            sw = phase_sweep(6 / 120, 1 / fps, e, 0.0, 0.0)
            say(f"  {fps:2.0f} i/s, détails 20 états/s, E = {e / MS:5.2f} ms, τ = 0, strict : états captés "
                f"au moins une fois (moy. φ) {100 * sw['state_capture_mean']:5.1f} %, pire cas "
                f"{sw['min_caps_worst']} pose(s) propre(s) par état, poses propres {100 * sw['frame_ok_mean']:5.1f} %, "
                f"poses propres par état (moy.) {sw['mean_caps']:.2f}")
    say()

    # --- 2. Table générale ------------------------------------------------------------------
    say("## 2. Cadences sûres : au moins une pose décodable par état QUELLE QUE SOIT la phase")
    say()
    say("Condition (CALCULÉ) : T_s ≥ n·T_c + τ + E·(1 − 2·α_max) pour n poses garanties. "
        "Pose maximale : E_max = (T_s − n·T_c − τ) / (1 − 2·α_max).")
    say("Colonnes : écran, tenue, états/s, caméra, E_max strict (α=0, τ=2 ms SUPPOSÉ) pour 1 et 2 poses "
        "garanties ; balayage numérique à E = 5 ms et E = 20 ms : part des phases avec un état perdu.")
    csv = ["display_hz,hold,states_per_s,camera_fps,emax1_strict_ms,emax2_strict_ms,"
           "emax1_alpha03_ms,lost_phase_E5,lost_phase_E20,state_capture_E5_avg,state_capture_E20_avg"]
    for disp in (120.0, 74.973):
        for hold in (1, 2, 3, 4, 5, 6, 8, 12):
            t_s = hold / disp
            for fps in (30.0, 60.0):
                t_c = 1 / fps
                e1 = max_exposure(t_s, t_c, 2 * MS, 0.0, 1)
                e2 = max_exposure(t_s, t_c, 2 * MS, 0.0, 2)
                e1a = max_exposure(t_s, t_c, 2 * MS, 0.3, 1)
                s5 = phase_sweep(t_s, t_c, 5 * MS, 2 * MS, 0.0, steps=240)
                s20 = phase_sweep(t_s, t_c, 20 * MS, 2 * MS, 0.0, steps=240)

                def fmt(sw):
                    if sw["lost_phase_frac"] is None:
                        return "balayage"
                    return f"{100 * sw['lost_phase_frac']:5.1f} %"

                say(f"  {disp:7.3f} Hz tenue {hold:2d} → {1 / t_s:6.2f} états/s, {fps:2.0f} i/s : "
                    f"E_max(1) {1000 * e1:5.1f} ms, E_max(2) {1000 * e2:5.1f} ms, E_max(1, α=0,3) {1000 * e1a:5.1f} ms ; "
                    f"phases à état perdu E=5 ms {fmt(s5)}, E=20 ms {fmt(s20)} ; "
                    f"états captés moy. {100 * s5['state_capture_mean']:5.1f} % / {100 * s20['state_capture_mean']:5.1f} %")
                csv.append(",".join(str(x) for x in (
                    disp, hold, f"{1 / t_s:.4f}", fps, f"{1000 * e1:.2f}", f"{1000 * e2:.2f}", f"{1000 * e1a:.2f}",
                    "" if s5["lost_phase_frac"] is None else f"{s5['lost_phase_frac']:.4f}",
                    "" if s20["lost_phase_frac"] is None else f"{s20['lost_phase_frac']:.4f}",
                    f"{s5['state_capture_mean']:.4f}", f"{s20['state_capture_mean']:.4f}")))
    with open(os.path.join(out_dir, "timing_safe_rates.csv"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(csv) + "\n")
    say()

    # --- 3. Dérive d'horloge -------------------------------------------------------------------
    say("## 3. Durée des périodes défavorables en fonction de l'écart d'horloge (CALCULÉ)")
    say()
    say("La phase φ glisse de ε secondes par seconde (ε = écart relatif écran/caméra). Une plage "
        "défavorable de largeur w dure w/ε et revient toutes les P/ε (P = période de phase = "
        "gcd(T_s, T_c)). Cas : 30 i/s, détails 50 ms, E = 20 ms, τ = 0, α_max = 0 (strict) et 0,3 "
        "(pertes de captures redondantes).")
    cases = [("α=0 : état sans pose propre", 0.0), ("α=0,3 : une image sur trois rejetée", 0.3)]
    for label, a in cases:
        if a == 0.0:
            sw = phase_sweep(6 / 120, t_c30, E, 0.0, 0.0)
            width = sw["bad_width_s"]
        else:
            # largeur de la plage où la capture redondante échoue (pertes 1/3)
            steps = 2000
            bad = 0
            for i in range(steps):
                phi = (i + 0.5) / steps * t_c30
                st = capture_stats(phi, 6 / 120, t_c30, E, 0.0, a)
                bad += st["frame_ok"] < 0.999
            width = bad / steps * (t_c30 / 2)
        period = t_c30 / 2
        say(f"  {label} : largeur {1000 * width:.2f} ms sur P = {1000 * period:.2f} ms")
        for ppm in (1, 10, 30, 100, 300, 1000):
            eps = ppm * 1e-6
            say(f"    ε = {ppm:4d} ppm : durée d'une plage {width / eps:9.1f} s, retour toutes les "
                f"{period / eps:9.1f} s")
    say()
    say("Sauts de phase de l'émetteur (MESURÉ : 337 rafraîchissements manqués estimés, 163 "
        "présentations en retard en 374,6 s ; l'état affiché est alors prolongé, car le compteur "
        "n de Broadcaster::present est celui des présentations, apps/desktop/src/broadcast.rs) : "
        "un saut de k rafraîchissements décale φ de k·8,33 ms. Modulo P = 16,67 ms (détails), k "
        "impair inverse la phase (± 8,33 ms) ; modulo 33,33 ms (B), k ≡ 2 (mod 4) échange la "
        "frontière B et la frontière détail seule (régime « toutes voies » ↔ « détails seuls »).")
    say()
    say(f"Lecture déroulante (MESURÉ) : {1000 * READOUT_SKEW_S:.2f} ms pour toute l'image ; un "
        "déplacement du téléphone qui fait glisser une rangée de tuiles de 10 % de la hauteur de "
        f"l'image décale sa phase de {0.1 * 1000 * READOUT_SKEW_S:.2f} ms.")

    with open(os.path.join(out_dir, "timing_model.txt"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
