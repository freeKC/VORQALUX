#!/usr/bin/env bash
# Campagne de l'essai croisé (intégration L5/L6) ; journal dans campagne.log
S=/d/dev/VORQALUX/VORQALUX_V3/tools/ff1_croise.sh
W=/d/dev/VORQALUX/work/ff1/L46/integ
run() { n=$1; shift; echo "=== $n : $* ($(date -u +%H:%M:%S))"; bash $S --work $W/$n --no-build "$@" 2>&1 | tail -8; echo "=== fin $n rc=${PIPESTATUS[0]} ($(date -u +%H:%M:%S))"; df -h /d | tail -1; }
run petit_c3_t6_drop10 --code 3 --hold 6 --drop 0.1 --states 90
run petit_c4_exp --code 4 --experimental-codes
run pleine_R_t8 --mode pleine --code 1 --hold 8 --size 9437184 --states 160
run pleine_T_t8 --mode pleine --code 3 --hold 8 --size 12582912 --states 160
run pleine_R_t6 --mode pleine --code 1 --hold 6 --size 11534336 --states 195
