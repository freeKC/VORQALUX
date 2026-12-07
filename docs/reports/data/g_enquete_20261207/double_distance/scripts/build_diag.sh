#!/usr/bin/env bash
# Construit le binaire de DIAGNOSTIC (copie rustinée des sources ec2a81c), 4 fils, hors ligne.
set -u
W=$TRAVAIL; D=$W/double_distance; T=$CHAINE
[ -d $D/cargo-home ] || cp -r $W/cargo-home $D/cargo-home
export RUSTUP_HOME=$T/rustup PATH=$T/cargo/bin:$PATH CARGO_HOME=$D/cargo-home CARGO_TARGET_DIR=$D/target-diag
cd $D/src_diag
/usr/bin/time -f "%e_s_%M_Kio" -o $D/build_diag.time cargo build --release --offline --locked -j 4 -p vorqalux > $D/build_diag.log 2>&1
echo "code $? $(cat $D/build_diag.time)" > $D/build_diag.done
