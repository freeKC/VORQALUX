#!/usr/bin/env bash
# Campagne du profilage du 2026-12-10 (rejouable). Variables :
#   VQ_BENCH  : vq_fast_bench construit en release (crates/fast/devbench, voir son Cargo.toml)
#   VQ_EX     : dossier des exemples release du workspace (ff1_bench, vq_ffi_multi_replay)
#   CAPTURES  : dossier des séances (<captures>/seanceB-20261204, <captures>/seanceG-20261206)
#   EXTRAIT   : extrait F-r3 du banc du téléphone (26 images, tools/ff1_bench_phone.sh prepare)
#   OUT       : dossier de sortie neuf
# Avant chaque passe : session non verrouillée (LogonUI absent) et charge relevées dans le journal.
set -u
H=$(dirname "$0")
G=$CAPTURES/seanceG-20261206
FR3=$CAPTURES/seanceB-20261204/F-r3/capture/s1_F-r3_143150
E1=$G/GC-E1/capture/s1_GC-E1_223942; E3=$G/GC-E3/capture/s1_GC-E3_224903
E4=$G/GC-E4/capture/s1_GC-E4_223710; E5=$G/GC-E5/capture/s1_GC-E5_225601
E5P=$G/GC-E5p/capture/s1_GC-E5p_225226
note() { echo "$(date +%H:%M:%S) $1 LogonUI=$(tasklist //FI 'IMAGENAME eq LogonUI.exe' | grep -ci logonui) charge=$(typeperf '\Processeur(_Total)\% temps processeur' -sc 2 2>/dev/null | grep '^"' | tail -1)" >> "$OUT/journal.txt"; }
mkdir -p "$OUT"
# 1. stages : coût par étage, un fil, 3 passes par jeu, sans puis avec l'égaliseur à voisinage
for r in 1 2 3; do note "ext r$r"; "$H/run_p.sh" 5555 "$OUT/stages_ext_r$r.log" "$VQ_BENCH" stages --capture "$EXTRAIT" --repeat 3 --neighbor-eq les-deux --detect-iso --out "$OUT/ext_r$r" --label ext; done
for j in "fr3|$FR3|200..440|--no-preload" "gce1|$E1|100..340|--no-preload" "gce3|$E3|300..900|--no-preload" "gce5p|$E5P|300..900|"; do
  IFS='|' read -r nom cap fr opt <<< "$j"
  for r in 1 2 3; do note "$nom r$r"; "$H/run_p.sh" 5555 "$OUT/stages_${nom}_r$r.log" "$VQ_BENCH" stages --capture "$cap" --frames "$fr" --repeat 2 --neighbor-eq les-deux $opt --out "$OUT/${nom}_r$r" --label "$nom"; done
done
python -I -X utf8 "$H/resume_stages.py" "$OUT" ext,fr3,gce1,gce3,gce5p > "$OUT/stages_parts.csv"
# 2. realtime : pipeline Ff1Realtime à x1 (et x1,5), 20 s, 3 passes par réglage
for x in "ext_f2|--capture $EXTRAIT --front-threads 2" "ext_f3|--capture $EXTRAIT --front-threads 3" \
         "ext_f3_egal|--capture $EXTRAIT --front-threads 3 --neighbor-eq" "ext_f3_x15|--capture $EXTRAIT --front-threads 3 --speed 1.5" \
         "gce1_f3|--capture $E1 --frames 100..160 --front-threads 3" "gce1_f3_egal|--capture $E1 --frames 100..160 --front-threads 3 --neighbor-eq" \
         "gce3_f3|--capture $E3 --frames 300..420 --front-threads 3" "gce5p_f3|--capture $E5P --frames 300..420 --front-threads 3"; do
  IFS='|' read -r nom args <<< "$x"
  for r in 1 2 3; do note "$nom r$r"; "$H/run_p.sh" 5555 "$OUT/rt_${nom}_r$r.log" "$VQ_BENCH" realtime $args --seconds 20 --out "$OUT/rt" --label "${nom}_r$r"; done
done
python -I -X utf8 "$H/resume_rt.py" "$OUT/rt" > "$OUT/realtime.csv"
# 3. LDPC (mots synthétiques) et ingestion vq-rx (RaptorQ, Merkle, écriture), 3 passes
for r in 1 2 3; do note "ldpc-ingest r$r"
  "$H/run_p.sh" 5555 "$OUT/ldpc_r$r.log" "$VQ_BENCH" ldpc --out "$OUT/ldpc" --label "r$r"
  "$H/run_p.sh" 5555 "$OUT/ingest_r$r.log" "$VQ_BENCH" ingest --work "$OUT/work_ingest_r$r" --out "$OUT/ingest" --label "r$r"; done
# 4. émission : rendu d'un état hors écran (cargo build --release -p vq-fast --example ff1_bench)
for r in 1 2 3; do note "rendu r$r"; PROC=ff1_bench "$H/run_p.sh" 5555 "$OUT/render_r$r.log" "$VQ_EX/ff1_bench" render --out "$OUT/render_r$r" --states 100; done
# 5. multi-sources (cargo build --release -p vq-ffi --example vq_ffi_multi_replay) : 1 puis 2 sources
for r in 1 2 3; do
  for c in "e4|--source $E4:0:600" "e5|--source $E5:0:600" "e4e5|--source $E4:0:600 --source $E5:0:600 --order interleaved"; do
    IFS='|' read -r nom args <<< "$c"; note "multi $nom r$r"
    PROC=vq_ffi_multi_replay "$H/run_p.sh" 5555 "$OUT/multi_${nom}_r$r.log" "$VQ_EX/vq_ffi_multi_replay" --store "$OUT/store_${nom}_r$r" $args --out "$OUT/multi_${nom}_r$r.json"
  done
done
