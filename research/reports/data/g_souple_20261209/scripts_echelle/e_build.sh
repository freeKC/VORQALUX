#!/usr/bin/env bash
# REC-G-22, contrôles B1 et B2 (DIAGNOSTIC) : construit vorqalux et ff1-labreplay depuis
# <travail>/<LOT>/src_diag (= src_depart + rustine du lot). Hors ligne, --locked.
# Variables OBLIGATOIRES : TRAVAIL (dossier de l'enquête G), CHAINE (chaîne Rust de la préparation),
# LOT (sous-dossier du lot : echelle ou norme).
set -u
: "${TRAVAIL:?définir TRAVAIL}"; : "${CHAINE:?définir CHAINE}"; : "${LOT:?définir LOT}"
A=$TRAVAIL/$LOT
[ -d "$A/cargo-home" ] || cp -r "$TRAVAIL/cargo-home" "$A/cargo-home"
export RUSTUP_HOME=$CHAINE/rustup PATH=$CHAINE/cargo/bin:$PATH CARGO_HOME=$A/cargo-home
cd "$A/src_diag"
cmp crates/fast/labreplay/Cargo.lock "$TRAVAIL/journaux/labreplay_Cargo.lock" && echo "verrou ff1-labreplay identique a celui de la preparation" > "$A/build.verrou"
CARGO_TARGET_DIR=$A/target-vorqalux /usr/bin/time -f "%e_s_%M_Kio" -o "$A/build_vq.time" cargo build --release --offline --locked -j 6 -p vorqalux > "$A/build_vq.log" 2>&1
echo "vorqalux code $? $(tail -1 "$A/build_vq.time")" > "$A/build.done"
CARGO_TARGET_DIR=$A/target-labreplay /usr/bin/time -f "%e_s_%M_Kio" -o "$A/build_lr.time" cargo build --release --offline --locked -j 6 \
  --manifest-path crates/fast/labreplay/Cargo.toml > "$A/build_lr.log" 2>&1
echo "ff1-labreplay code $? $(tail -1 "$A/build_lr.time")" >> "$A/build.done"
(cd "$A" && sha256sum target-vorqalux/release/vorqalux target-labreplay/release/ff1-labreplay) >> "$A/build.done"
grep -c "^warning" "$A/build_vq.log" "$A/build_lr.log" >> "$A/build.done"
echo FIN >> "$A/build.done"
