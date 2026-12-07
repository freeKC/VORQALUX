#!/usr/bin/env bash
# RELECTURE : copie des sources gelées + patch_egalite0.py, construction de ff1-labreplay, 4 fils,
# hors ligne. Témoin : journaux/build.fini.
R=$TRAVAIL/relecture_coset
W=$TRAVAIL
T=$CHAINE
mkdir -p $R/journaux
if [ ! -d $R/src ]; then cp -a $W/src/ec2a81c $R/src && python3 $R/scripts/patch_egalite0.py $R/src || { echo 9 > $R/journaux/build.fini; exit 9; }; fi
[ -d $R/cargo-home ] || cp -a $W/coset/cargo-home $R/cargo-home
export RUSTUP_HOME=$T/rustup PATH=$T/cargo/bin:$PATH CARGO_HOME=$R/cargo-home
cd $R/src
rustc -V; cargo -V
t0=$(date +%s)
CARGO_TARGET_DIR=$R/target cargo build --release --offline -j 4 --manifest-path crates/fast/labreplay/Cargo.toml; rc=$?
echo "code $rc ; durée $(( $(date +%s) - t0 )) s"
sha256sum $R/target/release/ff1-labreplay
echo $rc > $R/journaux/build.fini
