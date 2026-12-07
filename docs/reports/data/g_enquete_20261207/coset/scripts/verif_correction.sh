#!/usr/bin/env bash
# Correction après relecture (2026-12-07) : vérifie, sur la machine de calcul et dans des COPIES
# neuves des sources du commit gelé (jamais dans le dépôt), les deux propositions corrigées :
#  - application des .patch, construction de ff1-labreplay avec (a) et avec (a)+(b) ;
#  - tests : vq-softfec coset_egalites (avec (a)+(b)) et test unitaire de ff1-labreplay
#    (coset_tests, avec (a)+(b)) ;
#  - rejeux (mêmes options que decoder.sh, 4 fils) : GA-E3 et GC-E3 avec égaliseur et GC-E2 sans
#    égaliseur par (a) ; GC-E2 sans égaliseur et GC-E3 avec égaliseur par (a)+(b).
# Attendus écrits AVANT le calcul : GA-E3 (a) code 4 (fast_decode 1 080 / 1 081, chaîne non
# attestée) ; GC-E3 (a) code 7 ; GC-E2 brut (a) code 7 ; GC-E2 brut (ab) code 0 avec, au mot nul,
# produit_seulement_mot_nul 9 pour c2:2 ; GC-E3 (ab) code 0 avec 14 pour c2:2.
# Témoin : journaux/verif_correction.fini.
set -u
C=$TRAVAIL/coset
W=$TRAVAIL
T=$CHAINE
export RUSTUP_HOME=$T/rustup PATH=$T/cargo/bin:$PATH CARGO_HOME=$C/cargo-home
export RAYON_NUM_THREADS=4
unset VQ_TRACE_DIR VQ_COSET_CIBLE VQ_EGALITE0
S=$W/hors_bruts/seanceG-20261206
J=$C/journaux
for v in a ab; do
  rm -rf $C/src2-$v; cp -a $W/src/ec2a81c $C/src2-$v
  P=$(ls $C/patch/${v}_*.patch)
  (cd $C/src2-$v && patch -p1 --no-backup-if-mismatch < $P) || { echo "patch $v : échec"; echo 1 > $J/verif_correction.fini; exit 1; }
  (cd $C/src2-$v && CARGO_TARGET_DIR=$C/target2-$v cargo build --release --offline -j 4 \
     --manifest-path crates/fast/labreplay/Cargo.toml 2>&1 | grep -E "^(warning|error)|Finished" | head -20)
  echo "construction $v : ${PIPESTATUS[0]}"
done
cmp $C/src2-ab/crates/softfec/tests/coset_egalites.rs $C/patch/coset_egalites.rs && echo "test softfec du patch = fichier livré"
cd $C/src2-ab
t0=$(date +%s)
CARGO_TARGET_DIR=$C/target2-ab-ws timeout 900 cargo test --release --offline -j 4 -p vq-softfec \
  --test coset_egalites -- --nocapture 2>&1 | grep -vE "^\s+(Compiling|Running)" | tail -12
echo "test coset_egalites : ${PIPESTATUS[0]} ; $(( $(date +%s) - t0 )) s"
t0=$(date +%s)
CARGO_TARGET_DIR=$C/target2-ab timeout 900 cargo test --release --offline -j 4 \
  --manifest-path crates/fast/labreplay/Cargo.toml coset_tests -- --nocapture 2>&1 \
  | grep -vE "^\s+(Compiling|Running)" | tail -12
echo "test coset_tests (ff1-labreplay) : ${PIPESTATUS[0]} ; $(( $(date +%s) - t0 )) s"
rejouer() { # <variante> <prise> <émission> <fichier> <eq|brut>
  local v=$1 P=$2 EM=$3 F=$4 m=$5
  local CAP; CAP=$(ls -d $DONNEES/$P/capture/s1_${P}_*)
  local OUT=$C/rejeu/$P/${m}_correction_$v; rm -rf $OUT
  local EXTRA=""
  if [ "$m" = eq ]; then EXTRA="--neighbor-eq --codes affiche --fast-decode $S/analyse/$EM/rx/$P/dec_eq/rapport"; else EXTRA="--codes affiche"; fi
  /usr/bin/time -f "%e_s_%M_Kio" -o $OUT.time $C/target2-$v/release/ff1-labreplay ff1-run \
    --capture "$CAP" --file "$S/$F" --txlog "$S/$P/tx_log.jsonl" --out $OUT $EXTRA > $OUT.log 2>&1
  echo "rejeu $P $m, correction $v : code $? ; $(cat $OUT.time)"
}
GC=E20261206-223329-GC; GA=E20261206-231249-GA
rejouer a GA-E3 $GA gA_12m.bin eq
rejouer a GC-E2 $GC gC_512k.bin brut
rejouer ab GC-E2 $GC gC_512k.bin brut
rejouer a GC-E3 $GC gC_512k.bin eq
rejouer ab GC-E3 $GC gC_512k.bin eq
echo 0 > $J/verif_correction.fini
