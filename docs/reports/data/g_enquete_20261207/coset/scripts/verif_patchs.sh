#!/usr/bin/env bash
# Vérifie, sur la machine de calcul et dans des COPIES des sources du commit gelé, les deux
# propositions (jamais appliquées au dépôt) : construction de ff1-labreplay avec (a) seul et avec
# (a)+(b), exploration puis test de vq-softfec (coset_egalites.rs), et rejeu de GC-E2 sans
# égaliseur par les deux binaires (attendu : code 7 avec (a) seul, code 0 avec (a)+(b)).
# 4 fils. Témoin : journaux/verif_patchs.fini.
set -u
C=$TRAVAIL/coset
W=$TRAVAIL
T=$CHAINE
export RUSTUP_HOME=$T/rustup PATH=$T/cargo/bin:$PATH CARGO_HOME=$C/cargo-home
export RAYON_NUM_THREADS=4
unset VQ_TRACE_DIR VQ_COSET_CIBLE
S=$W/hors_bruts/seanceG-20261206
CAP=$(ls -d $DONNEES/GC-E2/capture/s1_GC-E2_*)
for v in a ab; do
  rm -rf $C/src-$v; cp -a $W/src/ec2a81c $C/src-$v
  P=$(ls $C/patch/${v}_*.patch)
  (cd $C/src-$v && patch -p1 --no-backup-if-mismatch < $P) || { echo "patch $v : échec"; echo 1 > $C/journaux/verif_patchs.fini; exit 1; }
  (cd $C/src-$v && CARGO_TARGET_DIR=$C/target-$v cargo build --release --offline -j 4 \
     --manifest-path crates/fast/labreplay/Cargo.toml 2>&1 | tail -3)
  echo "construction $v : $?"
done
# Test de vq-softfec (patch b) : exploration, puis test.
cd $C/src-ab
CARGO_TARGET_DIR=$C/target-ab-ws timeout 1500 cargo test --release --offline -j 4 -p vq-softfec \
  --test coset_egalites -- --ignored --nocapture 2>&1 | tail -30
CARGO_TARGET_DIR=$C/target-ab-ws timeout 900 cargo test --release --offline -j 4 -p vq-softfec \
  --test coset_egalites -- --nocapture 2>&1 | tail -15
echo "test coset_egalites : ${PIPESTATUS[0]}"
# Rejeu GC-E2 sans égaliseur par les deux binaires corrigés.
for v in a ab; do
  OUT=$C/rejeu/GC-E2/brut_patch_$v; rm -rf $OUT
  /usr/bin/time -f "%e_s_%M_Kio" -o $OUT.time $C/target-$v/release/ff1-labreplay ff1-run \
    --capture "$CAP" --file "$S/gC_512k.bin" --txlog "$S/GC-E2/tx_log.jsonl" --out $OUT \
    --codes affiche > $OUT.log 2>&1
  echo "rejeu GC-E2 brut, patch $v : code $? ; $(cat $OUT.time)"
done
echo 0 > $C/journaux/verif_patchs.fini
