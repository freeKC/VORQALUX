#!/usr/bin/env bash
# Construit vorqalux (apps/cli) en release depuis les sources gelees ec2a81c.
. $TRAVAIL/scripts/env.sh
cd $W/src/ec2a81c
rustc -V; cargo -V
t0=$(date +%s.%N)
cargo build --release --offline --locked -j 8 -p vorqalux; rc=$?
t1=$(date +%s.%N)
echo "code $rc ; duree $(python3 -c "print(round($t1-$t0,1))") s"
echo $rc > $W/journaux/build_cli.fini
