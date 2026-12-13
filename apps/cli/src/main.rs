//! Binaire `vorqalux-lab` (nommé `vorqalux` avant IND-I2-13) : voir la bibliothèque
//! `vorqalux_cli` pour la logique.

#![forbid(unsafe_code)]

fn main() {
    let stdout = std::io::stdout();
    let stderr = std::io::stderr();
    let code =
        vorqalux_cli::cli::main_with(std::env::args_os(), &mut stdout.lock(), &mut stderr.lock());
    std::process::exit(code);
}
