#!/usr/bin/env bash
# Tests de research/tools/ff1_bench_phone.sh contre le FAUX adb (fake_adb.sh) : aucun téléphone, aucun
# réseau, rien hors du dossier de travail.
#
#   crates/fast/devbench/tests/bench_phone_test.sh [PREP_SOURCE] [DOSSIER_DE_TRAVAIL]
#
# PREP_SOURCE : préparation réelle (défaut D:/dev/VORQALUX/work/ff1/banc_v2/prep) ; on en tire un
# extrait de 8 images (rangs 0..8 de l'extrait), puis `prepare --no-build --neighbor-eq` refait la référence PC dessus (les
# binaires viennent du répertoire cible du banc, déjà compilés). Le binaire Windows tient lieu de
# binaire Android sur le faux téléphone. Scénarios : dry-run (run, soutenu, borne --minutes),
# préparation périmée, run nominal avec l'égaliseur (identité des réglages _egal), étape en échec,
# coupure de liaison au milieu de run puis reprise (et `rapatrier --dry-run` sans aucun appel ni
# écriture), soutenu nominal (relevés, tableau, colonne « Hors rejeu » et veille simulée),
# soutenu interrompu par DEUX signaux successifs pendant un rapatriement lent, coupure pendant un
# soutenu puis reprise, soutenu détaché débranché puis rapatrié (et `run` refusé tant que le
# détaché est sur le téléphone), reliquat de provenance inconnue refusé puis rapatrié ; à chaque
# fois : code de retour, téléphone nettoyé (ou non, quand la liaison est coupée), numéro de série
# absent de toutes les sorties. Code 0 si tout passe, 1 sinon.
set -uo pipefail
depot="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
src="${1:-D:/dev/VORQALUX/work/ff1/banc_v2/prep}"
w="${2:-/d/dev/VORQALUX/work/ff1/banc_v2/tests}"
S="$depot/research/tools/ff1_bench_phone.sh"
FAKE="$depot/crates/fast/devbench/tests/fake_adb.sh"
SERIAL=FAKE0SERIAL0123
export RT_SECONDS=2 VQB_POLL_S=1
pass=0 fail=0
ok() { pass=$((pass + 1)); echo "  OK   $*"; }
ko() { fail=$((fail + 1)); echo "  ÉCHEC $*"; }
check() { if eval "$2"; then ok "$1"; else ko "$1"; fi; }
phone_clean() { [ ! -e "$1/data/local/tmp/vqbench" ]; }
no_proc() { [ -z "$(PATH="$1/fakebin:$PATH" pidof vq_fast_bench 2>/dev/null)" ]; }

rm -rf "$w"; mkdir -p "$w/logs"
P="$w/prep"
echo "== préparation de test (extrait de 8 images de $src) =="
mkdir -p "$P/bin"
"$src/bin/vq_fast_bench.exe" excerpt --capture "$src/extrait" --frames 0..8 --out "$P/extrait" > "$w/logs/prep.txt" 2>&1 \
  && bash "$S" prepare --no-build --neighbor-eq --prep "$P" >> "$w/logs/prep.txt" 2>&1
check "prepare --no-build --neighbor-eq (code 0)" '[ $? = 0 ]'
check "manifeste : égaliseur oui, réglages _egal" 'grep -q "^egaliseur oui" "$P/manifeste.txt" && grep -q "suivi_n2_egal_k2" "$P/manifeste.txt"'
export FAKE_BIN="$P/bin/vq_fast_bench.exe"

run_s() { # nom racine_du_faux_téléphone arguments… ; code dans $rc, console dans logs/nom.txt
  local n="$1" r="$2"; shift 2
  FAKE_ROOT="$r" bash "$S" "$@" --adb "$FAKE" > "$w/logs/$n.txt" 2>&1
  rc=$?
}

echo "== 1. dry-run =="
run_s dry_run "$w/ph_dry" run --dry-run --neighbor-eq --prep "$P" --out "$w/o_dry_run"
check "run --dry-run : code 0" '[ $rc = 0 ]'
check "run --dry-run : aucun appel à adb" '[ ! -e "$w/ph_dry/.appels" ]'
check "run --dry-run : stages les-deux et variantes, realtime x1_f4_egal, pkill sans -f, suppression à part" \
  'grep -q "neighbor-eq les-deux,oui:f32,oui:k2" "$w/logs/dry_run.txt" && grep -q "x1_f4_egal" "$w/logs/dry_run.txt" \
   && grep -q "pkill vq_fast_bench" "$w/logs/dry_run.txt" && ! grep -q "pkill -f" "$w/logs/dry_run.txt" && grep -qx "\[dry-run\] adb shell rm -rf /data/local/tmp/vqbench" "$w/logs/dry_run.txt"'
run_s dry_soutenu "$w/ph_dry" soutenu --dry-run --prep "$P" --out "$w/o_dry_soutenu"
check "soutenu --dry-run : code 0, durée annoncée, 34 passes" '[ $rc = 0 ] && grep -q "DURÉE ANNONCÉE : 23 min 53 s" "$w/logs/dry_soutenu.txt" && grep -q "plan : 34 passe" "$w/logs/dry_soutenu.txt"'
run_s dry_minutes "$w/ph_dry" soutenu --dry-run --prep "$P" --out "$w/o_dry_minutes" --minutes 10
check "soutenu --dry-run --minutes 10 : passes au-delà NOT RUN" '[ $rc = 0 ] && grep -q "NOT RUN s1" "$w/logs/dry_minutes.txt" && grep -q "NOT RUN b" "$w/logs/dry_minutes.txt"'
check "dry-run : aucun appel à adb" '[ ! -e "$w/ph_dry/.appels" ]'

echo "== 2. préparation périmée ou incomplète =="
# Copie par Python : sous MSYS, `cp` confond bin/vq_fast_bench et bin/vq_fast_bench.exe.
copytree() { python -I -c "import shutil,sys; shutil.copytree(sys.argv[1], sys.argv[2])" "$(cygpath -m "$1")" "$(cygpath -m "$2")"; }
copytree "$P" "$w/prep_perimee"
python -I -c "import sys;p=sys.argv[1];s=open(p,encoding='utf-8',newline='').read().replace('sources ','sources 0000',1);open(p,'w',encoding='utf-8',newline='').write(s)" "$w/prep_perimee/manifeste.txt"
FAKE_ROOT="$w/ph_stale" bash "$S" verifier --prep "$w/prep_perimee" > "$w/logs/verifier.txt" 2>&1; rc=$?
check "verifier sur une préparation périmée : code 3" '[ $rc = 3 ] && grep -q PÉRIMÉE "$w/logs/verifier.txt"'
run_s stale "$w/ph_stale" run --prep "$w/prep_perimee" --out "$w/o_stale"
check "run sur une préparation périmée : code 3, rien poussé (aucun appel à adb)" '[ $rc = 3 ] && [ ! -e "$w/ph_stale/.appels" ]'
run_s stale_s "$w/ph_stale" soutenu --prep "$w/prep_perimee" --out "$w/o_stale_s"
check "soutenu sur une préparation périmée : code 3" '[ $rc = 3 ] && [ ! -e "$w/ph_stale/.appels" ]'
copytree "$P" "$w/prep_exe"
printf 'x' >> "$w/prep_exe/bin/vq_fast_bench.exe"
FAKE_ROOT="$w/ph_stale" bash "$S" verifier --prep "$w/prep_exe" > "$w/logs/verifier_exe.txt" 2>&1; rc=$?
check "verifier : binaire Windows différent du manifeste : code 3" '[ $rc = 3 ] && grep -q "INCOHÉRENTE : bin/vq_fast_bench.exe" "$w/logs/verifier_exe.txt"'
rm -rf "$w/prep_exe"
run_s out_used "$w/ph_stale" run --prep "$P" --out "$w/o_stale"
check "run vers un dossier de sortie non vide : refus (code 64), aucun appel à adb" '[ $rc = 64 ] && [ ! -e "$w/ph_stale/.appels" ]'
FAKE_ROOT="$w/ph_stale" bash "$S" verifier --prep "$P" --neighbor-eq > "$w/logs/verifier_ok.txt" 2>&1; rc=$?
check "verifier --neighbor-eq sur la préparation de test : code 0" '[ $rc = 0 ]'

echo "== 3. run nominal avec l'égaliseur =="
run_s run_ok "$w/ph_run" run --quick --neighbor-eq --prep "$P" --out "$w/o_run"
check "run --neighbor-eq : code 0" '[ $rc = 0 ]'
check "run : téléphone nettoyé, aucun processus" 'phone_clean "$w/ph_run" && no_proc "$w/ph_run"'
check "run : réglages _egal et variantes comparés au PC (identité de l'égaliseur)" \
  'grep -q "identité arm64 de l.égaliseur (critère : au bit près) : 6 réglage(s) _egal comparé(s) au PC, 6 identiques au bit" "$w/o_run/resume.txt" && grep -q "différents au bit ou non comparés : aucun" "$w/o_run/resume.txt"'
check "run : realtime x1_f3_egal et x1_f4_egal rapatriés" '[ -f "$w/o_run/json/realtime_x1_f3_egal.json" ] && [ -f "$w/o_run/json/realtime_x1_f4_egal.json" ]'
check "run : pkill -f jamais employé (le faux pkill le refuse)" '! grep -rq "REFUSÉ" "$w/o_run" "$w/logs/run_ok.txt"'
check "run : ligne finale du journal « FIN DU BANC : code 0 », rapatriement en un appel"   'tail -n 1 "$w/o_run/journal.txt" | grep -q "== FIN DU BANC : code 0" && grep -q "pull /data/local/tmp/vqbench/out/\. " "$w/ph_run/.appels"'

echo "== 3b. identité de l'égaliseur différente du PC (référence altérée) =="
copytree "$P" "$w/prep_alteree"
python -I - "$(cygpath -m "$w/prep_alteree/reference_pc/stages_pc.json")" <<'PYEOF'
import json, sys
p = sys.argv[1]
j = json.load(open(p, encoding="utf-8"))
for s in j["reglages"]:
    if s["nom"] == "suivi_n2_egal_k2":
        s["decodage"]["empreinte_blocs"] = "0" * 64
open(p, "w", encoding="utf-8", newline="\n").write(json.dumps(j, ensure_ascii=False, indent=2))
PYEOF
run_s run_alt "$w/ph_alt" run --quick --neighbor-eq --prep "$w/prep_alteree" --out "$w/o_alt"
check "égaliseur différent au bit du PC (même décodage) : code 4, réglage désigné" \
  '[ $rc = 4 ] && grep -q "différents au bit ou non comparés : stages_.*/suivi_n2_egal_k2" "$w/o_alt/resume.txt"'
check "identité différente : téléphone nettoyé" 'phone_clean "$w/ph_alt" && no_proc "$w/ph_alt"'

echo "== 4. une étape en échec =="
FAKE_FAIL_MATCH="ldpc --affinity" run_s run_fail "$w/ph_fail" run --quick --neighbor-eq --prep "$P" --out "$w/o_fail"
check "étape ldpc en échec : code 1" '[ $rc = 1 ] && grep -q "ÉCHEC de l.étape ldpc" "$w/o_fail/journal.txt"'
check "étape en échec : téléphone nettoyé" 'phone_clean "$w/ph_fail" && no_proc "$w/ph_fail"'

echo "== 5. coupure de liaison au milieu de run, puis reprise =="
FAKE_CUT_ON="stages --capture" run_s run_cut "$w/ph_cut" run --quick --neighbor-eq --prep "$P" --out "$w/o_cut"
check "coupure : nettoyage tenté, échec signalé par le code 5" '[ $rc = 5 ] && grep -q "nettoyage NON VÉRIFIÉ" "$w/o_cut/journal.txt"'
check "coupure : étapes suivantes NOT RUN (liaison perdue)" 'grep -q "NOT RUN (liaison perdue)" "$w/o_cut/journal.txt"'
check "coupure : le dossier reste sur le faux téléphone (rien ne peut l'effacer sans liaison)" '[ -e "$w/ph_cut/data/local/tmp/vqbench" ]'
rm -f "$w/ph_cut/.coupure"
n_appels=$(wc -l < "$w/ph_cut/.appels"); sum_avant=$(cat "$w/o_cut/etat_banc.txt" "$w/o_cut/journal.txt" | sha256sum)
run_s run_reprise_dry "$w/ph_cut" rapatrier --dry-run --out "$w/o_cut"
check "rapatrier --dry-run : code 0, aucun appel à adb, rien écrit dans le dossier du banc"   '[ $rc = 0 ] && [ "$(wc -l < "$w/ph_cut/.appels")" = "$n_appels" ] && [ "$(cat "$w/o_cut/etat_banc.txt" "$w/o_cut/journal.txt" | sha256sum)" = "$sum_avant" ] && grep -q "\[dry-run\] adb shell rm -rf" "$w/logs/run_reprise_dry.txt"'
run_s run_reprise "$w/ph_cut" rapatrier --out "$w/o_cut"
check "rapatrier après la coupure : code 1 (étape coupée), téléphone nettoyé" '[ $rc = 1 ] && phone_clean "$w/ph_cut"'
check "rapatrier : realtime d'avant la coupure rapatriés" '[ -f "$w/o_cut/json/realtime_x1.json" ]'

echo "== 6. soutenu nominal (plan réduit) =="
run_s soutenu_ok "$w/ph_s" soutenu --prep "$P" --out "$w/o_s" --plan 2:1,2e:1 --balayage 1.5 --balayage-fils 2 --passe-s 3 --balayage-s 2 --releve-s 1
check "soutenu : code 0" '[ $rc = 0 ]'
check "soutenu : téléphone nettoyé, aucun processus" 'phone_clean "$w/ph_s" && no_proc "$w/ph_s"'
check "soutenu : 4 passes rapatriées (2 avec l'égaliseur)" '[ $(ls "$w/o_s/json"/realtime_*.json | wc -l) = 4 ] && [ -f "$w/o_s/json/realtime_s02_f2_egal.json" ] && [ -f "$w/o_s/json/realtime_b04_v1.5_f2_egal.json" ]'
check "soutenu : relevés sans historique de dumpsys battery, avec alimentation, températures, fréquences" \
  '! grep -q ACTION_BATTERY_CHANGED "$w/o_s/json/releves.txt" && grep -q "USB powered: true" "$w/o_s/json/releves.txt" && grep -q "mName=SKIN" "$w/o_s/json/releves.txt" && grep -q "^frequence policy4 coeurs 4,5,6 cur 1056000 max_permis 1632000" "$w/o_s/json/releves.txt"'
check "soutenu : tableau final (passes et relevés)" 'grep -q "Égaliseur" "$w/o_s/tableau.md" && grep -q "| USB |" "$w/o_s/tableau.md" && grep -q "38.2" "$w/o_s/tableau.md"'

echo "== 6b. colonne « Hors rejeu » : veille simulée (durée murale allongée de 60 s) =="
mkdir -p "$w/veille"; cp "$w"/o_s/json/realtime_*.json "$w"/o_s/json/avancement.txt "$w/veille/"
python -I -c "import sys,re;p=sys.argv[1];s=open(p,encoding='utf-8',newline='').read();s=re.sub(r'(fin s01_f2 \d+ rc=0 mur_s=)(\d+)',lambda m:m.group(1)+str(int(m.group(2))+60),s);open(p,'w',encoding='utf-8',newline='').write(s)" "$(cygpath -m "$w/veille/avancement.txt")"
python -I -X utf8 "$depot/research/reports/data/ff1_L8_banc_S24/tableau.py" "$(cygpath -m "$w/veille")" > "$w/logs/tableau_veille.txt" 2>&1
check "tableau : passe s01 marquée « VEILLE ? », les autres non"   'grep "/s01_f2 " "$w/logs/tableau_veille.txt" | grep -q "VEILLE ?" && [ "$(grep -c "VEILLE ?" "$w/logs/tableau_veille.txt")" = 1 ] && grep -q "Hors rejeu" "$w/o_s/tableau.md" && ! grep -q "VEILLE ?" "$w/o_s/tableau.md"'

echo "== 7. soutenu interrompu par DEUX signaux TERM (le second pendant un rapatriement lent) =="
FAKE_PULL_DELAY=4 FAKE_ROOT="$w/ph_int" bash "$S" soutenu --prep "$P" --out "$w/o_int" --plan 2:4 --balayage aucun --passe-s 6 --adb "$FAKE" > "$w/logs/soutenu_int.txt" 2>&1 &
sp=$!
for _ in $(seq 1 120); do grep -q "^debut s02" "$w/ph_int/data/local/tmp/vqbench/out/avancement.txt" 2>/dev/null && break; sleep 0.5; done
kill -TERM "$sp"
for _ in $(seq 1 120); do grep -q "sortie avant la fin" "$w/o_int/journal.txt" 2>/dev/null && break; sleep 0.25; done
sleep 1; kill -TERM "$sp" 2>/dev/null; second=$?
wait "$sp"; rc=$?
check "interruption : second TERM envoyé pendant le piège, code 130, nettoyage vérifié, ligne finale"   '[ $second = 0 ] && [ $rc = 130 ] && grep -q "INTERRUPTION (TERM)" "$w/o_int/journal.txt" && grep -q "téléphone nettoyé" "$w/o_int/journal.txt" && tail -n 1 "$w/o_int/journal.txt" | grep -q "FIN DU BANC : code 130"'
sleep 2
check "interruption : téléphone nettoyé, aucun processus du banc" 'phone_clean "$w/ph_int" && no_proc "$w/ph_int"'
check "interruption : passe 1 rapatriée avant le nettoyage" '[ -f "$w/o_int/json/realtime_s01_f2.json" ]'

echo "== 8. coupure pendant un soutenu, puis reprise =="
FAKE_ROOT="$w/ph_scut" bash "$S" soutenu --prep "$P" --out "$w/o_scut" --plan 2:2 --balayage aucun --passe-s 4 --releve-s 2 --adb "$FAKE" > "$w/logs/soutenu_cut.txt" 2>&1 &
sp=$!
# Coupure une fois le lancement constaté par le PC (« plan lancé ») et la passe 1 commencée.
for _ in $(seq 1 120); do grep -q "plan lancé" "$w/logs/soutenu_cut.txt" 2>/dev/null \
  && grep -q "^debut s01" "$w/ph_scut/data/local/tmp/vqbench/out/avancement.txt" 2>/dev/null && break; sleep 0.5; done
: > "$w/ph_scut/.coupure"
wait "$sp"; rc=$?
check "coupure pendant le soutenu : code 5 (nettoyage non vérifié)" '[ $rc = 5 ] && grep -q "LIAISON ADB PERDUE" "$w/o_scut/journal.txt"'
for _ in $(seq 1 120); do grep -q "^FIN" "$w/ph_scut/data/local/tmp/vqbench/out/avancement.txt" 2>/dev/null && break; sleep 0.5; done
rm -f "$w/ph_scut/.coupure"
run_s soutenu_reprise "$w/ph_scut" rapatrier --out "$w/o_scut"
check "rapatrier après la coupure : code 0, 2 passes, téléphone nettoyé" '[ $rc = 0 ] && [ $(ls "$w/o_scut/json"/realtime_*.json | wc -l) = 2 ] && phone_clean "$w/ph_scut"'

echo "== 9. soutenu détaché, débranché puis rapatrié =="
run_s soutenu_det "$w/ph_det" soutenu --prep "$P" --out "$w/o_det" --plan 2:2 --balayage aucun --passe-s 3 --releve-s 1 --detache
check "détaché : code 10, dossier laissé sur le téléphone" '[ $rc = 10 ] && [ -e "$w/ph_det/data/local/tmp/vqbench/soutenu_appareil.sh" ]'
echo non > "$w/ph_det/alimentation"
n_appels=$(wc -l < "$w/ph_det/.appels")
run_s det_conflit "$w/ph_det" run --quick --prep "$P" --out "$w/o_det_conflit"
check "run pendant le détaché : refus (code 3), rien poussé, le détaché n'est pas touché"   '[ $rc = 3 ] && grep -q "REFUS : un banc précédent" "$w/o_det_conflit/journal.txt" && grep -q "rapatrier --out .*o_det" "$w/o_det_conflit/journal.txt" && [ -e "$w/ph_det/data/local/tmp/vqbench/soutenu_appareil.sh" ] && ! tail -n +$((n_appels + 1)) "$w/ph_det/.appels" | grep -q "^push"'
for _ in $(seq 1 120); do grep -q "^FIN" "$w/ph_det/data/local/tmp/vqbench/out/avancement.txt" 2>/dev/null && break; sleep 0.5; done
check "détaché : le script du téléphone a effacé binaire et extrait en fin de plan" '[ ! -e "$w/ph_det/data/local/tmp/vqbench/extrait" ] && [ ! -e "$w/ph_det/data/local/tmp/vqbench/vq_fast_bench" ]'
echo USB > "$w/ph_det/alimentation"
run_s soutenu_det_r "$w/ph_det" rapatrier --out "$w/o_det"
check "détaché : rapatrier, code 0, téléphone nettoyé" '[ $rc = 0 ] && phone_clean "$w/ph_det" && no_proc "$w/ph_det"'
check "détaché : relevés « non branché » dans le tableau" 'grep -q "| non |" "$w/o_det/tableau.md"'

echo "== 9b. reliquat de provenance inconnue (dossier laissé par un banc d'avant) =="
mkdir -p "$w/ph_rel/data/local/tmp/vqbench/out"; echo '{"reliquat": 1}' > "$w/ph_rel/data/local/tmp/vqbench/out/vieux.json"
run_s rel_run "$w/ph_rel" run --quick --prep "$P" --out "$w/o_rel_run"
check "reliquat : run refusé (code 3), rien poussé, reliquat intact"   '[ $rc = 3 ] && ! grep -q "^push" "$w/ph_rel/.appels" && [ -f "$w/ph_rel/data/local/tmp/vqbench/out/vieux.json" ]'
run_s rel_rap "$w/ph_rel" rapatrier --out "$w/o_rel"
check "reliquat : rapatrier vers un dossier neuf, code 0, rapatrié, téléphone nettoyé"   '[ $rc = 0 ] && [ -f "$w/o_rel/json/vieux.json" ] && phone_clean "$w/ph_rel"'

echo "== 10. numéro de série =="
check "numéro de série absent de toutes les sorties et consoles" '! grep -rlF "$SERIAL" "$w"/o_* "$w/logs"'
check "masquage effectif (« <appareil> » dans un journal d'erreur)" 'grep -rqF "<appareil>" "$w"/o_* "$w/logs"'

echo "== bilan : $pass réussi(s), $fail échec(s) =="
[ "$fail" = 0 ]
