//! Commandes de la caméra (pose, mise au point, gain) : résolution de la demande d'après la
//! plage annoncée par le pilote, réglage, et REMISE EN ÉTAT à la fermeture de la source.
//!
//! Portable et sans code non sûr : chaque capture (modules `mf` et `v4l2`) ne fait qu'implémenter
//! [`CameraControls`] sur les commandes de la caméra ; les tests emploient une caméra fictive. La
//! forme des échanges est celle de Windows ; une capture dont le pilote compte ou se règle autrement
//! le dit par les méthodes facultatives de l'interface (V4L2). Règles :
//! * Chaque commande demandée est résolue d'après la plage du pilote ([`resolve`]), réglée, et le
//!   résultat de l'appel est publié (acceptée, refusée, laissée telle quelle et pourquoi). Un
//!   refus n'arrête jamais la réception.
//! * Une commande n'est modifiée que si l'état voulu diffère de l'état relu ; son état d'avant
//!   (mode automatique ou manuel, et valeur) est alors gardé par [`ControlGuard`].
//! * À la fermeture ([`ControlGuard::restore`], appelée par la fin de la réception, sinon par la
//!   destruction de la source ou du garde, y compris pendant une panique), chaque commande
//!   modifiée est remise dans son état d'avant, et seulement elle. Le compte rendu dit ce qui a
//!   été rétabli ou l'échec du rétablissement ; un échec n'est jamais une erreur de réception.

use crate::args::Ctl;

/// Commande de la caméra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Prop {
    /// Pose, en log2 secondes (`IAMCameraControl`).
    Exposure,
    /// Mise au point (`IAMCameraControl`, unités du pilote).
    Focus,
    /// Gain (`IAMVideoProcAmp`, unités du pilote).
    Gain,
}

impl Prop {
    /// Toutes les commandes, dans l'ordre du réglage.
    pub const ALL: [Prop; 3] = [Prop::Exposure, Prop::Focus, Prop::Gain];

    /// Clé publiée dans le bilan (sauf unité propre au système : [`CameraControls::key`]).
    pub fn key(self) -> &'static str {
        match self {
            Prop::Exposure => "pose_log2_s",
            Prop::Focus => "mise_au_point",
            Prop::Gain => "gain",
        }
    }
}

/// Plage annoncée par le pilote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CtlRange {
    pub min: i32,
    pub max: i32,
    /// Pas entre deux valeurs admises (0 ou négatif : compté comme 1).
    pub step: i32,
    pub default: i32,
    /// Le pilote annonce un mode automatique.
    pub auto_possible: bool,
    /// Le pilote annonce un réglage manuel.
    pub manual_possible: bool,
}

impl CtlRange {
    fn step(&self) -> i64 {
        i64::from(self.step.max(1))
    }

    /// `v` est une valeur admise (dans la plage, sur le pas).
    pub fn admits(&self, v: i32) -> bool {
        (self.min..=self.max).contains(&v)
            && (i64::from(v) - i64::from(self.min)).rem_euclid(self.step()) == 0
    }

    /// Plus grande valeur admise.
    pub fn top(&self) -> Option<i32> {
        (self.max >= self.min).then(|| {
            let span = i64::from(self.max) - i64::from(self.min);
            (i64::from(self.min) + span / self.step() * self.step()) as i32
        })
    }

    /// Valeur admise la plus proche de `target` parmi celles qui ne dépassent pas `at_most` (à
    /// égale distance, la plus grande) ; `None` si aucune ne convient.
    pub fn nearest_at_most(&self, target: i32, at_most: i32) -> Option<i32> {
        let (min, step) = (i64::from(self.min), self.step());
        let hi = i64::from(self.max.min(at_most));
        if hi < min {
            return None;
        }
        // Valeurs admises de part et d'autre de la cible ramenée dans [min, hi].
        let t = i64::from(target).clamp(min, hi);
        let below = min + (t - min) / step * step;
        [below, below + step]
            .into_iter()
            .filter(|v| (min..=hi).contains(v))
            .min_by_key(|v| ((v - i64::from(target)).abs(), std::cmp::Reverse(*v)))
            .map(|v| v as i32)
    }
}

/// Valeur d'une commande : mode et valeur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CtlValue {
    pub value: i32,
    /// Mode automatique (sinon manuel).
    pub auto: bool,
}

impl CtlValue {
    fn json(self) -> serde_json::Value {
        serde_json::json!({
            "valeur": self.value,
            "mode": if self.auto { "auto" } else { "manuel" },
        })
    }
}

/// État d'une commande exposée par le pilote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CtlState {
    pub range: CtlRange,
    /// Valeur relue (`None` : lecture refusée par le pilote).
    pub current: Option<CtlValue>,
}

/// Accès aux commandes d'une caméra.
pub trait CameraControls {
    /// État de la commande ; `Err` : non exposée (interface absente, propriété inconnue du
    /// pilote), avec le motif.
    fn state(&self, p: Prop) -> Result<CtlState, String>;
    /// Règle la commande ; `Err` : refus du pilote, avec le motif.
    fn set(&self, p: Prop, v: CtlValue) -> Result<(), String>;
    /// Remet la commande dans son état d'avant sa première modification, `before`. À redéfinir si
    /// [`CtlValue`] ne dit pas tout cet état.
    fn restore(&self, p: Prop, before: CtlValue) -> Result<(), String> {
        self.set(p, before)
    }
    /// Clé publiée dans le bilan, qui dit l'unité du pilote.
    fn key(&self, p: Prop) -> &'static str {
        p.key()
    }
    /// Demande traduite dans l'unité du pilote (la pose est demandée en log2 secondes).
    fn request(&self, _p: Prop, ctl: Ctl) -> Ctl {
        ctl
    }
    /// Ce que l'état de la commande a de propre au pilote, ajouté au relevé.
    fn details(&self, _p: Prop) -> Option<serde_json::Value> {
        None
    }
}

/// Relevé publiable de toutes les commandes (plages, valeur et mode).
pub fn read_all(c: &dyn CameraControls) -> serde_json::Value {
    let mut out = serde_json::Map::new();
    for p in Prop::ALL {
        let mut v = match c.state(p) {
            Err(e) => serde_json::json!(e),
            Ok(s) => serde_json::json!({
                "min": s.range.min, "max": s.range.max, "pas": s.range.step,
                "defaut": s.range.default,
                "auto_possible": s.range.auto_possible,
                "manuel_possible": s.range.manual_possible,
                "valeur": s.current.map(|c| c.value),
                "mode": s.current.map(|c| if c.auto { "auto" } else { "manuel" }),
            }),
        };
        if let (Some(m), Some(d)) = (v.as_object_mut(), c.details(p)) {
            m.insert("pilote".into(), d);
        }
        out.insert(c.key(p).into(), v);
    }
    serde_json::Value::Object(out)
}

/// Résolution d'une demande d'après l'état de la commande.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved {
    /// Commande laissée telle quelle (motif publié).
    Leave(String),
    /// État voulu.
    Set(CtlValue),
}

/// Résout `ctl` d'après `s`. Les demandes explicites (`Auto`, `Manual`) sont transmises telles
/// quelles, le pilote décide ; les demandes relatives à la plage (`ManualNear`, `ManualMax`,
/// réglages recommandés) exigent un réglage manuel annoncé et un état d'avant lisible (sans
/// quoi la commande ne pourrait pas être rétablie) : à défaut, la commande est laissée telle
/// quelle.
pub fn resolve(ctl: Ctl, s: &CtlState) -> Resolved {
    let relative = |v: Option<i32>, none: &str| -> Resolved {
        if !s.range.manual_possible {
            return Resolved::Leave("réglage manuel non annoncé par le pilote".into());
        }
        if s.current.is_none() {
            return Resolved::Leave(
                "état actuel illisible : il ne pourrait pas être rétabli".into(),
            );
        }
        match v {
            Some(value) => Resolved::Set(CtlValue { value, auto: false }),
            None => Resolved::Leave(none.into()),
        }
    };
    match ctl {
        Ctl::Unchanged => Resolved::Leave("non demandée".into()),
        Ctl::Auto => Resolved::Set(CtlValue {
            value: s.current.map_or(s.range.default, |c| c.value),
            auto: true,
        }),
        Ctl::Manual(value) => Resolved::Set(CtlValue { value, auto: false }),
        Ctl::ManualNear { target, at_most } => relative(
            s.range.nearest_at_most(target, at_most),
            &format!("aucune valeur admise au plus égale à {at_most}"),
        ),
        Ctl::ManualMax => relative(s.range.top(), "plage vide"),
    }
}

/// Commande modifiée par la réception : son état d'avant.
#[derive(Debug, Clone, Copy)]
struct Changed {
    prop: Prop,
    before: Option<CtlValue>,
}

/// Commandes d'une caméra pendant une réception : réglage, puis remise en état garantie (à la
/// fin de la réception, sinon à la destruction du garde, y compris pendant une panique).
pub struct ControlGuard<C: CameraControls> {
    ctl: C,
    changed: Vec<Changed>,
    restored: Option<serde_json::Value>,
}

impl<C: CameraControls> ControlGuard<C> {
    /// Garde sur `ctl`, sans aucune commande modifiée.
    pub fn new(ctl: C) -> ControlGuard<C> {
        ControlGuard {
            ctl,
            changed: Vec::new(),
            restored: None,
        }
    }

    /// Accès aux commandes.
    pub fn controls(&self) -> &C {
        &self.ctl
    }

    /// Relevé publiable de toutes les commandes.
    pub fn read(&self) -> serde_json::Value {
        read_all(&self.ctl)
    }

    /// Applique les demandes, dans l'ordre ; rend le compte rendu par commande (demandée, état
    /// voulu, résultat de l'appel). Ne rend jamais d'erreur : un refus est publié et la
    /// réception continue avec ce que la caméra donne.
    pub fn apply(&mut self, requests: &[(Prop, Ctl)]) -> serde_json::Value {
        let mut out = serde_json::Map::new();
        for &(prop, asked) in requests {
            let ctl = self.ctl.request(prop, asked);
            let mut j = serde_json::json!({"demandee": asked.label()});
            if ctl != asked {
                j["demandee_au_pilote"] = ctl.label().into();
            }
            let call = match self.ctl.state(prop) {
                Err(_) if ctl == Ctl::Unchanged => "non demandée".to_string(),
                Err(e) => format!("laissée telle quelle : {e}"),
                Ok(s) => match resolve(ctl, &s) {
                    Resolved::Leave(why) if ctl == Ctl::Unchanged => why,
                    Resolved::Leave(why) => format!("laissée telle quelle : {why}"),
                    Resolved::Set(v) if s.current == Some(v) => {
                        j["visee"] = v.json();
                        "déjà dans l'état voulu : non modifiée".into()
                    }
                    Resolved::Set(v) => {
                        j["visee"] = v.json();
                        match self.ctl.set(prop, v) {
                            Ok(()) => {
                                if !self.changed.iter().any(|c| c.prop == prop) {
                                    self.changed.push(Changed {
                                        prop,
                                        before: s.current,
                                    });
                                }
                                // Le garde a de nouveau quelque chose à rétablir.
                                self.restored = None;
                                "acceptée".into()
                            }
                            Err(e) => format!("refusée : {e}"),
                        }
                    }
                },
            };
            j["appel"] = call.into();
            out.insert(self.ctl.key(prop).into(), j);
        }
        serde_json::Value::Object(out)
    }

    /// Remet chaque commande modifiée dans son état d'avant (dans l'ordre inverse du réglage),
    /// une seule fois : un second appel rend le même compte rendu sans rien refaire. Ne rend
    /// jamais d'erreur : un échec est publié dans le compte rendu.
    pub fn restore(&mut self) -> serde_json::Value {
        if let Some(r) = &self.restored {
            return r.clone();
        }
        let r = if self.changed.is_empty() {
            serde_json::json!("aucune commande modifiée par la réception : rien à rétablir")
        } else {
            let mut out = serde_json::Map::new();
            for c in self.changed.iter().rev() {
                let j = match c.before {
                    None => serde_json::json!({
                        "retablie": false,
                        "motif": "état d'avant illisible : non rétablie",
                    }),
                    Some(b) => match self.ctl.restore(c.prop, b) {
                        Ok(()) => serde_json::json!({
                            "retablie": true,
                            "etat_d_avant": b.json(),
                            "relue": self.ctl.state(c.prop).ok()
                                .and_then(|s| s.current).map(CtlValue::json),
                        }),
                        Err(e) => serde_json::json!({
                            "retablie": false,
                            "etat_d_avant": b.json(),
                            "motif": format!("refusée : {e}"),
                        }),
                    },
                };
                out.insert(self.ctl.key(c.prop).into(), j);
            }
            serde_json::Value::Object(out)
        };
        self.changed.clear();
        self.restored = Some(r.clone());
        r
    }
}

impl<C: CameraControls> Drop for ControlGuard<C> {
    fn drop(&mut self) {
        // Filet : fin sans `restore` (erreur avant le bilan, panique, abandon de la source).
        let _ = self.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    /// Caméra fictive : plages, états, refus choisis ; journal des réglages.
    #[derive(Default)]
    struct Fake {
        states: HashMap<Prop, CtlState>,
        refuse: Vec<Prop>,
        /// Refus seulement à partir de ce nombre d'appels (échec du rétablissement).
        refuse_after: Option<usize>,
        calls: Vec<(Prop, CtlValue)>,
    }

    #[derive(Clone, Default)]
    struct Cam(Rc<RefCell<Fake>>);

    impl CameraControls for Cam {
        fn state(&self, p: Prop) -> Result<CtlState, String> {
            self.0
                .borrow()
                .states
                .get(&p)
                .copied()
                .ok_or_else(|| "propriété non exposée par le pilote".into())
        }
        fn set(&self, p: Prop, v: CtlValue) -> Result<(), String> {
            let mut f = self.0.borrow_mut();
            let n = f.calls.len();
            if f.refuse.contains(&p) || f.refuse_after.is_some_and(|k| n >= k) {
                return Err("0x80070057".into());
            }
            f.calls.push((p, v));
            let s = f.states.get_mut(&p).ok_or("absente")?;
            s.current = Some(v);
            Ok(())
        }
    }

    fn range(min: i32, max: i32, step: i32, default: i32, manual: bool) -> CtlRange {
        CtlRange {
            min,
            max,
            step,
            default,
            auto_possible: true,
            manual_possible: manual,
        }
    }

    fn val(value: i32, auto: bool) -> Option<CtlValue> {
        Some(CtlValue { value, auto })
    }

    /// Webcam de la séance : pose de -11 à -3, automatique à -5 ; gain de 0 à 128, manuel à 64 ;
    /// mise au point non exposée.
    fn session_webcam() -> Cam {
        let c = Cam::default();
        let mut f = c.0.borrow_mut();
        f.states.insert(
            Prop::Exposure,
            CtlState {
                range: range(-11, -3, 1, -5, true),
                current: val(-5, true),
            },
        );
        f.states.insert(
            Prop::Gain,
            CtlState {
                range: range(0, 128, 1, 64, true),
                current: val(64, false),
            },
        );
        drop(f);
        c
    }

    fn recommended() -> [(Prop, Ctl); 3] {
        [
            (Prop::Exposure, crate::recommended::EXPOSURE),
            (Prop::Focus, Ctl::Unchanged),
            (Prop::Gain, crate::recommended::GAIN),
        ]
    }

    fn now(c: &Cam, p: Prop) -> Option<CtlValue> {
        c.0.borrow().states[&p].current
    }

    #[test]
    fn short_exposure_follows_the_driver_range() {
        let st = |min, max, step, manual| CtlState {
            range: range(min, max, step, -5, manual),
            current: val(-5, true),
        };
        let ctl = crate::recommended::EXPOSURE;
        let set = |v| {
            Resolved::Set(CtlValue {
                value: v,
                auto: false,
            })
        };
        assert_eq!(resolve(ctl, &st(-11, -3, 1, true)), set(-7), "-7 admise");
        assert_eq!(
            resolve(ctl, &st(-13, -8, 1, true)),
            set(-8),
            "plus proche ≤ -6"
        );
        assert_eq!(resolve(ctl, &st(-6, 0, 1, true)), set(-6));
        // Pas de 2 depuis -12 : -8 et -6 à égale distance de -7, la plus longue est prise.
        assert_eq!(resolve(ctl, &st(-12, -2, 2, true)), set(-6));
        // Pas de 2 depuis -13 : -7 admise.
        assert_eq!(resolve(ctl, &st(-13, -1, 2, true)), set(-7));
        // Rien d'admis au plus à -6 : laissée telle quelle.
        assert!(matches!(
            resolve(ctl, &st(-5, 0, 1, true)),
            Resolved::Leave(_)
        ));
        // Réglage manuel non annoncé : laissée telle quelle.
        assert!(matches!(
            resolve(ctl, &st(-11, -3, 1, false)),
            Resolved::Leave(_)
        ));
        // État illisible : non réglée (elle ne pourrait pas être rétablie).
        let blind = CtlState {
            current: None,
            ..st(-11, -3, 1, true)
        };
        assert!(matches!(resolve(ctl, &blind), Resolved::Leave(_)));
    }

    #[test]
    fn gain_goes_to_the_top_of_the_range() {
        let st = |min, max, step| CtlState {
            range: range(min, max, step, 64, true),
            current: val(64, false),
        };
        let top = |s: CtlState| match resolve(Ctl::ManualMax, &s) {
            Resolved::Set(v) => Some(v.value),
            Resolved::Leave(_) => None,
        };
        assert_eq!(top(st(0, 128, 1)), Some(128));
        assert_eq!(top(st(0, 255, 2)), Some(254), "sur le pas");
        assert_eq!(top(st(5, 1, 1)), None, "plage vide");
        let no_manual = CtlState {
            range: range(0, 128, 1, 64, false),
            current: val(64, false),
        };
        assert_eq!(top(no_manual), None);
    }

    /// Réglages recommandés puis remise en état : chaque commande modifiée revient à son mode
    /// et à sa valeur d'avant, la commande non demandée n'est jamais touchée, le compte rendu le
    /// dit, et un second appel ne refait rien.
    #[test]
    fn modified_controls_are_restored_and_only_them() {
        let cam = session_webcam();
        let mut g = ControlGuard::new(cam.clone());
        let applied = g.apply(&recommended());
        assert_eq!(applied["pose_log2_s"]["appel"], "acceptée", "{applied}");
        assert_eq!(applied["pose_log2_s"]["visee"]["valeur"], -7);
        assert_eq!(applied["gain"]["appel"], "acceptée");
        assert_eq!(applied["gain"]["visee"]["valeur"], 128);
        assert_eq!(applied["mise_au_point"]["appel"], "non demandée");
        assert_eq!(now(&cam, Prop::Exposure), val(-7, false));
        assert_eq!(now(&cam, Prop::Gain), val(128, false));
        let r = g.restore();
        assert_eq!(
            now(&cam, Prop::Exposure),
            val(-5, true),
            "pose automatique rendue"
        );
        assert_eq!(now(&cam, Prop::Gain), val(64, false), "gain 64 rendu");
        assert_eq!(r["pose_log2_s"]["retablie"], true, "{r}");
        assert_eq!(r["pose_log2_s"]["relue"]["mode"], "auto");
        assert_eq!(r["gain"]["relue"]["valeur"], 64);
        assert!(r.get("mise_au_point").is_none(), "{r}");
        let calls = cam.0.borrow().calls.len();
        assert_eq!(calls, 4, "deux réglages, deux rétablissements");
        assert_eq!(g.restore(), r, "second appel : même compte rendu");
        drop(g);
        assert_eq!(
            cam.0.borrow().calls.len(),
            calls,
            "rien refait à la destruction"
        );
    }

    /// Commande déjà dans l'état voulu : non modifiée, donc non rétablie.
    #[test]
    fn a_control_already_in_the_wanted_state_is_not_touched() {
        let cam = session_webcam();
        cam.0
            .borrow_mut()
            .states
            .get_mut(&Prop::Gain)
            .unwrap()
            .current = val(128, false);
        let mut g = ControlGuard::new(cam.clone());
        let applied = g.apply(&recommended());
        assert_eq!(
            applied["gain"]["appel"],
            "déjà dans l'état voulu : non modifiée"
        );
        let r = g.restore();
        assert!(
            r.get("gain").is_none() && r.get("pose_log2_s").is_some(),
            "{r}"
        );
        let calls = cam.0.borrow().calls.clone();
        assert!(calls.iter().all(|(p, _)| *p == Prop::Exposure), "{calls:?}");
    }

    /// Refus du pilote : publié, la commande garde son état et n'est pas « rétablie » ; aucune
    /// commande modifiée : rien à rétablir.
    #[test]
    fn a_refused_control_is_reported_and_left_alone() {
        let cam = session_webcam();
        cam.0.borrow_mut().refuse = vec![Prop::Exposure, Prop::Gain];
        let mut g = ControlGuard::new(cam.clone());
        let applied = g.apply(&recommended());
        let call = applied["pose_log2_s"]["appel"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(call.starts_with("refusée"), "{call}");
        assert_eq!(now(&cam, Prop::Exposure), val(-5, true));
        let r = g.restore();
        assert!(
            r.as_str().is_some_and(|s| s.contains("rien à rétablir")),
            "{r}"
        );
        assert!(cam.0.borrow().calls.is_empty());
    }

    /// Échec du rétablissement : publié, sans erreur ni panique.
    #[test]
    fn a_failed_restore_is_reported() {
        let cam = session_webcam();
        let mut g = ControlGuard::new(cam.clone());
        g.apply(&recommended());
        cam.0.borrow_mut().refuse_after = Some(2);
        let r = g.restore();
        assert_eq!(r["gain"]["retablie"], false, "{r}");
        assert!(r["gain"]["motif"].as_str().unwrap().starts_with("refusée"));
        assert_eq!(r["gain"]["etat_d_avant"]["valeur"], 64);
        assert_eq!(r["pose_log2_s"]["retablie"], false);
    }

    /// Commande explicite sur un état illisible : réglée, mais signalée non rétablie.
    #[test]
    fn an_unreadable_previous_state_is_reported_as_not_restored() {
        let cam = session_webcam();
        cam.0
            .borrow_mut()
            .states
            .get_mut(&Prop::Gain)
            .unwrap()
            .current = None;
        let mut g = ControlGuard::new(cam.clone());
        let applied = g.apply(&[(Prop::Gain, Ctl::Manual(100))]);
        assert_eq!(applied["gain"]["appel"], "acceptée");
        let r = g.restore();
        assert_eq!(r["gain"]["retablie"], false, "{r}");
        assert_eq!(cam.0.borrow().calls.len(), 1, "aucun réglage au hasard");
    }

    /// Commande absente du pilote : laissée telle quelle, publiée.
    #[test]
    fn a_missing_control_is_left_alone() {
        let cam = session_webcam();
        let mut g = ControlGuard::new(cam.clone());
        let applied = g.apply(&[(Prop::Focus, Ctl::Auto)]);
        assert_eq!(
            applied["mise_au_point"]["appel"],
            "laissée telle quelle : propriété non exposée par le pilote"
        );
        let all = g.read();
        assert_eq!(all["mise_au_point"], "propriété non exposée par le pilote");
        assert_eq!(all["gain"]["valeur"], 64);
        assert_eq!(all["pose_log2_s"]["mode"], "auto");
    }

    /// Filet de destruction : sans appel à `restore` (erreur avant le bilan), et pendant une
    /// panique, les commandes modifiées sont rétablies.
    #[test]
    fn dropping_the_guard_restores_even_during_a_panic() {
        let cam = session_webcam();
        {
            let mut g = ControlGuard::new(cam.clone());
            g.apply(&recommended());
            assert_eq!(now(&cam, Prop::Gain), val(128, false));
        }
        assert_eq!(now(&cam, Prop::Exposure), val(-5, true));
        assert_eq!(now(&cam, Prop::Gain), val(64, false));

        let cam = session_webcam();
        let inner = cam.clone();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let mut g = ControlGuard::new(inner);
            g.apply(&recommended());
            panic!("panique simulée pendant la réception");
        }));
        assert!(r.is_err());
        assert_eq!(now(&cam, Prop::Exposure), val(-5, true));
        assert_eq!(now(&cam, Prop::Gain), val(64, false));
    }
}
