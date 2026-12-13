//! Panique à la frontière : texte de la charge, exécution gardée.
//!
//! Les liaisons JNI sont déjà gardées par `jni::EnvUnowned::with_env` (qui rattrape la panique
//! et la remet à leur politique d'erreur) ; elles ne prennent ici que [`panic_text`], chacune
//! avec son texte de repli d'avant (« charge de panique non textuelle » pour la réception,
//! « cause inconnue » pour l'émission). [`guard`] servira aux points d'entrée sans `jni` (ABI C,
//! WebAssembly).

use std::any::Any;
use std::panic::{catch_unwind, UnwindSafe};

/// Repli de [`guard`] quand la charge de panique n'est pas un texte.
pub const NON_TEXT_PANIC: &str = "charge de panique non textuelle";

/// Texte d'une charge de panique (`&str` ou `String`, ce que produisent `panic!` et
/// `std::panic::panic_any` d'un texte), `None` sinon ; ne panique jamais.
pub fn panic_text(payload: &(dyn Any + Send)) -> Option<String> {
    if let Some(s) = payload.downcast_ref::<&'static str>() {
        Some((*s).to_owned())
    } else {
        payload.downcast_ref::<String>().cloned()
    }
}

/// Exécute `f` en rattrapant une panique : `Err` porte son texte ([`panic_text`], sinon
/// [`NON_TEXT_PANIC`]). La charge n'est pas libérée (sa destruction pourrait elle-même
/// paniquer) : elle fuit, comme dans les liaisons JNI.
pub fn guard<R>(f: impl FnOnce() -> R + UnwindSafe) -> Result<R, String> {
    catch_unwind(f).map_err(|payload| {
        let text = panic_text(payload.as_ref()).unwrap_or_else(|| NON_TEXT_PANIC.to_owned());
        std::mem::forget(payload);
        text
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_of_str_and_string_payloads_only() {
        let a: Box<dyn Any + Send> = Box::new("boum");
        assert_eq!(panic_text(a.as_ref()).as_deref(), Some("boum"));
        let b: Box<dyn Any + Send> = Box::new(String::from("boum 2"));
        assert_eq!(panic_text(b.as_ref()).as_deref(), Some("boum 2"));
        let c: Box<dyn Any + Send> = Box::new(42u32);
        assert_eq!(panic_text(c.as_ref()), None);
    }

    #[test]
    fn guard_turns_a_panic_into_an_error() {
        assert_eq!(guard(|| 7), Ok(7));
        let v = 3;
        assert_eq!(
            guard(move || -> u32 { panic!("valeur {v} refusée") }),
            Err("valeur 3 refusée".to_owned())
        );
        assert_eq!(
            guard(|| -> u32 { std::panic::panic_any(5u8) }),
            Err(NON_TEXT_PANIC.to_owned())
        );
        // Après une panique rattrapée, une nouvelle exécution gardée fonctionne.
        assert_eq!(guard(|| "ok"), Ok("ok"));
    }
}
