#!/usr/bin/env bash
# Décodages de l'émission E20261206-231249-GA (G-A, c2:3x10,c2:0x6) : commandes de FF1_A5_types_meles.md § 1, binaires figés de la séance. Reprise : relancer (fait = sauté).
set -u
RX=("<séance>/bin/vorqalux.exe")
LR=("<séance>/bin/ff1-labreplay.exe")
cd <séance>/analyse/E20261206-231249-GA
d() { local o=$1; shift; if [ -f "$o/rapport/summary.json" ]; then echo "$o : déjà fait"; return 0; fi; "${RX[@]}" fast-decode "$@" --out "$o" --force > "$o.log" 2>&1; echo "$o : code $? (0 PASS, 2 INCOMPLETE, 3 FAIL, 4 REFUSED, 5 NOTHING_RECEIVED)"; }
# GA-E1 (3840x2160, contrôle OK)
d rx/GA-E1/dec_eq --capture "<séance>/GA-E1/capture/s1_GA-E1_231633" --expect-sha256 fb46d22b627d02ff23506c4d6b5a8bcd5ad8faaa8da5fa54ef33da72e900b287 --neighbor-eq      # verdict
d rx/GA-E1/dec --capture "<séance>/GA-E1/capture/s1_GA-E1_231633" --expect-sha256 fb46d22b627d02ff23506c4d6b5a8bcd5ad8faaa8da5fa54ef33da72e900b287                    # publié, sans égaliseur
[ -f rx/GA-E1/ff1run_eq/types_rejeu.csv ] || { "${LR[@]}" ff1-run --capture "<séance>/GA-E1/capture/s1_GA-E1_231633" --file "<séance>/gA_12m.bin" --txlog "<séance>/GA-E1/tx_log.jsonl" --out rx/GA-E1/ff1run_eq --neighbor-eq --codes affiche --fast-decode rx/GA-E1/dec_eq/rapport > rx/GA-E1/ff1run_eq.log 2>&1; echo "rx/GA-E1/ff1run_eq : code $? (0 cohérent)"; }      # GMI par type AVEC égaliseur : clause (a), D1
[ -f rx/GA-E1/ff1run/types_rejeu.csv ] || { "${LR[@]}" ff1-run --capture "<séance>/GA-E1/capture/s1_GA-E1_231633" --file "<séance>/gA_12m.bin" --txlog "<séance>/GA-E1/tx_log.jsonl" --out rx/GA-E1/ff1run --codes affiche > rx/GA-E1/ff1run.log 2>&1; echo "rx/GA-E1/ff1run : code $? (0 cohérent)"; }      # GMI du produit, sans égaliseur : publiée
# GA-E3 (1920x1080, contrôle OK)
d rx/GA-E3/dec_eq --capture "<séance>/GA-E3/capture/s1_GA-E3_231821" --expect-sha256 fb46d22b627d02ff23506c4d6b5a8bcd5ad8faaa8da5fa54ef33da72e900b287 --neighbor-eq      # verdict
d rx/GA-E3/dec --capture "<séance>/GA-E3/capture/s1_GA-E3_231821" --expect-sha256 fb46d22b627d02ff23506c4d6b5a8bcd5ad8faaa8da5fa54ef33da72e900b287                    # publié, sans égaliseur
d rx/GA-E3/dec_xd --capture "<séance>/GA-E3/capture/s1_GA-E3_231821" --expect-sha256 fb46d22b627d02ff23506c4d6b5a8bcd5ad8faaa8da5fa54ef33da72e900b287 --neighbor-eq --types exclude-densest      # condition 5
[ -f rx/GA-E3/ff1run_eq/types_rejeu.csv ] || { "${LR[@]}" ff1-run --capture "<séance>/GA-E3/capture/s1_GA-E3_231821" --file "<séance>/gA_12m.bin" --txlog "<séance>/GA-E3/tx_log.jsonl" --out rx/GA-E3/ff1run_eq --neighbor-eq --codes affiche --fast-decode rx/GA-E3/dec_eq/rapport > rx/GA-E3/ff1run_eq.log 2>&1; echo "rx/GA-E3/ff1run_eq : code $? (0 cohérent)"; }      # GMI par type AVEC égaliseur : clause (a), D1
[ -f rx/GA-E3/ff1run/types_rejeu.csv ] || { "${LR[@]}" ff1-run --capture "<séance>/GA-E3/capture/s1_GA-E3_231821" --file "<séance>/gA_12m.bin" --txlog "<séance>/GA-E3/tx_log.jsonl" --out rx/GA-E3/ff1run --codes affiche > rx/GA-E3/ff1run.log 2>&1; echo "rx/GA-E3/ff1run : code $? (0 cohérent)"; }      # GMI du produit, sans égaliseur : publiée
echo "decoder.sh : fini ; bilan : python -I -X utf8 <séance>/gel-ec2a81c/bilan/ff1h_croise_bilan.py --work <séance>/analyse/E20261206-231249-GA"
