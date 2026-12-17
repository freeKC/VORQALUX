#!/usr/bin/env bash
# Construit, sur la machine de calcul, ff1-labreplay DE DIAGNOSTIC (copie des sources du commit
# gelé + patch_diag.py), 4 fils, hors ligne, sans Cargo.lock nouveau (celui de la construction de
# référence est copié avec les sources). Témoin : journaux/build_diag.fini (code de retour).
C=$TRAVAIL/coset
T=$CHAINE
export RUSTUP_HOME=$T/rustup PATH=$T/cargo/bin:$PATH CARGO_HOME=$C/cargo-home
cd $C/src
rustc -V; cargo -V
t0=$(date +%s.%N)
CARGO_TARGET_DIR=$C/target-diag cargo build --release --offline -j 4 --manifest-path crates/fast/labreplay/Cargo.toml; rc=$?
t1=$(date +%s.%N)
echo "code $rc ; durée $(python3 -c "print(round($t1-$t0,1))") s"
sha256sum $C/target-diag/release/ff1-labreplay
echo $rc > $C/journaux/build_diag.fini
