#!/usr/bin/env bash
# Construit ff1-labreplay (crates/fast/labreplay, hors workspace) en release depuis les sources gelees,
# comme G_seance_mode_emploi.md § 1 (b) : resolution hors ligne sans Cargo.lock prealable.
. $TRAVAIL/scripts/env.sh
cd $W/src/ec2a81c
rustc -V; cargo -V
t0=$(date +%s.%N)
CARGO_TARGET_DIR=$W/target-labreplay cargo build --release --offline -j 8 --manifest-path crates/fast/labreplay/Cargo.toml; rc=$?
t1=$(date +%s.%N)
echo "code $rc ; duree $(python3 -c "print(round($t1-$t0,1))") s"
echo $rc > $W/journaux/build_labreplay.fini
