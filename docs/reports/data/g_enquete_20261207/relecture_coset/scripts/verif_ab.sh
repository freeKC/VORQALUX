#!/usr/bin/env bash
# RELECTURE : applique le patch (a)+(b) LIVRÉ sur une copie neuve du commit gelé, lance le test
# coset_egalites et construit ff1-labreplay (4 fils, hors ligne). Témoin : journaux/verif_ab.fini.
R=$TRAVAIL/relecture_coset
W=$TRAVAIL
T=$CHAINE
export RUSTUP_HOME=$T/rustup PATH=$T/cargo/bin:$PATH CARGO_HOME=$R/cargo-home
rm -rf $R/src-ab; cp -a $W/src/ec2a81c $R/src-ab; cd $R/src-ab
patch -p1 < $R/ab.patch; echo "patch : $?"
cmp crates/softfec/tests/coset_egalites.rs $R/coset_egalites_livre.rs && echo "test du patch = fichier livré" || echo "test du patch DIFFÉRENT du fichier livré"
t0=$(date +%s)
CARGO_TARGET_DIR=$R/target-ab cargo test --release --offline -j 4 -p vq-softfec --test coset_egalites -- --nocapture; echo "test : $? ; $(( $(date +%s) - t0 )) s"
CARGO_TARGET_DIR=$R/target-ab cargo build --release --offline -j 4 --manifest-path crates/fast/labreplay/Cargo.toml; echo "construction labreplay : $?"
echo 0 > $R/journaux/verif_ab.fini
