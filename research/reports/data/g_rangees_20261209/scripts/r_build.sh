#!/usr/bin/env bash
# REC-G-21 (DIAGNOSTIC) : construit ff1-labreplay et vorqalux à partir de la copie rustinée des sources
# de diagnostic (<travail>/rangees/src_diag = src_depart + rustine.patch). Hors ligne, --locked, verrous
# de la préparation. Variables : TRAVAIL (dossier de l enquête G), CHAINE (chaîne Rust de la préparation).
set -u
W=${TRAVAIL:?definir TRAVAIL}; R=$W/rangees; T=${CHAINE:?definir CHAINE}
[ -d "$R/cargo-home" ] || cp -r "$W/cargo-home" "$R/cargo-home"
export RUSTUP_HOME=$T/rustup PATH=$T/cargo/bin:$PATH CARGO_HOME=$R/cargo-home
cd "$R/src_diag"
cmp crates/fast/labreplay/Cargo.lock "$W/journaux/labreplay_Cargo.lock" && echo "verrou ff1-labreplay identique a celui de la preparation" > "$R/build.verrou"
CARGO_TARGET_DIR=$R/target-labreplay /usr/bin/time -f "%e_s_%M_Kio" -o "$R/build_lr.time" cargo build --release --offline --locked -j 6 \
  --manifest-path crates/fast/labreplay/Cargo.toml > "$R/build_lr.log" 2>&1
echo "ff1-labreplay code $? $(tail -1 "$R/build_lr.time")" > "$R/build.done"
CARGO_TARGET_DIR=$R/target-vorqalux /usr/bin/time -f "%e_s_%M_Kio" -o "$R/build_vq.time" cargo build --release --offline --locked -j 6 -p vorqalux \
  > "$R/build_vq.log" 2>&1
echo "vorqalux code $? $(tail -1 "$R/build_vq.time")" >> "$R/build.done"
sha256sum "$R/target-labreplay/release/ff1-labreplay" "$R/target-vorqalux/release/vorqalux" | sed "s#$R/##" >> "$R/build.done"
echo FIN >> "$R/build.done"
