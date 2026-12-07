# Environnement de construction de l enquete G (machine de calcul) : chaine Rust partagee en lecture.
W=$TRAVAIL
T=$CHAINE
export RUSTUP_HOME=$T/rustup PATH=$T/cargo/bin:$PATH
export CARGO_HOME=$W/cargo-home CARGO_TARGET_DIR=$W/target
