//! Sorties de la console. Une écriture qui échoue est abandonnée : la sortie peut être fermée pendant
//! une réception (terminal fermé, tube dont le lecteur est parti), et `println!` paniquerait alors
//! avant la finalisation de la session, la livraison du fichier et le bilan.

use std::fmt::Arguments;
use std::io::Write;

fn line(mut to: impl Write, text: Arguments<'_>) {
    let _ = to.write_fmt(text).and_then(|()| to.write_all(b"\n"));
}

/// Ligne sur la sortie standard, sans panique si elle est fermée.
pub fn out(text: Arguments<'_>) {
    line(std::io::stdout().lock(), text);
}

/// Ligne sur la sortie d'erreur, sans panique si elle est fermée.
pub fn err(text: Arguments<'_>) {
    line(std::io::stderr().lock(), text);
}

/// `println!` sans panique : [`out`].
macro_rules! say {
    ($($text:tt)*) => {
        $crate::console::out(format_args!($($text)*))
    };
}
pub(crate) use say;
