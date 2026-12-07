#!/usr/bin/env bash
# Étude de pureté : construit ff1-labreplay à partir des sources de DIAGNOSTIC déjà rustinées de
# l'enquête double distance (copiées ici, aucune ligne ajoutée) : ff1-run emploie le front du produit
# (vq_fast::ff1::Ff1Receiver), qui lit donc VQ_DIAG_PURITY. Hors ligne, verrou de la préparation.
set -u
# Variables à définir : TRAVAIL (<travail>), DONNEES (<données>), CHAINE (chaîne Rust), FICHIERS (fichiers émis).
W=$TRAVAIL; P=$W/purete; T=$CHAINE
[ -d "$P/src_diag" ] || cp -r "$W/double_distance/src_diag" "$P/src_diag"
[ -d "$P/cargo-home" ] || cp -r "$W/cargo-home" "$P/cargo-home"
cmp "$P/src_diag/crates/fast/labreplay/Cargo.lock" "$W/journaux/labreplay_Cargo.lock" && echo "verrou identique a celui de la preparation" > "$P/build_lr.verrou"
export RUSTUP_HOME=$T/rustup PATH=$T/cargo/bin:$PATH CARGO_HOME=$P/cargo-home CARGO_TARGET_DIR=$P/target-labreplay-diag
cd "$P/src_diag"
/usr/bin/time -f "%e_s_%M_Kio" -o "$P/build_lr.time" cargo build --release --offline --locked -j 8 \
  --manifest-path crates/fast/labreplay/Cargo.toml > "$P/build_lr.log" 2>&1
echo "code $? $(tail -1 "$P/build_lr.time")" > "$P/build_lr.done"
