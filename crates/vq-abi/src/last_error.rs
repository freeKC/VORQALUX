//! Message de la dernière erreur, par fil (et par bibliothèque : chaque bibliothèque liée
//! statiquement à cette crate a sa propre variable de fil). Texte non contractuel : l'hôte teste
//! le code de retour, le message n'est qu'une aide.

use std::cell::{Cell, RefCell};

thread_local! {
    static LAST: RefCell<String> = const { RefCell::new(String::new()) };
    static STATUS: Cell<i32> = const { Cell::new(0) };
}

/// Retient `message` comme dernière erreur du fil courant.
pub fn set_last_error(message: impl Into<String>) {
    let m = message.into();
    // Pendant la destruction des variables du fil, l'accès échoue : le message est perdu.
    let _ = LAST.try_with(|l| *l.borrow_mut() = m);
}

/// Dernière erreur du fil courant (vide si aucune).
pub fn last_error() -> String {
    LAST.try_with(|l| l.borrow().clone()).unwrap_or_default()
}

/// Retient le code `status` du dernier appel du fil courant (liaisons qui rendent `null` pour une
/// erreur : le code se relit ensuite).
pub fn set_last_status(status: i32) {
    let _ = STATUS.try_with(|s| s.set(status));
}

/// Dernier code retenu par [`set_last_status`] sur le fil courant (0 si aucun).
pub fn last_status() -> i32 {
    STATUS.try_with(Cell::get).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_error_is_per_thread() {
        set_last_error("[IO] disque plein");
        assert_eq!(last_error(), "[IO] disque plein");
        std::thread::spawn(|| assert_eq!(last_error(), ""))
            .join()
            .unwrap();
        set_last_error(String::from("autre"));
        assert_eq!(last_error(), "autre");
        set_last_status(-13);
        assert_eq!(last_status(), -13);
        std::thread::spawn(|| assert_eq!(last_status(), 0))
            .join()
            .unwrap();
    }
}
