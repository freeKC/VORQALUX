#!/usr/bin/env bash
# Fuzzing des parseurs et des décodeurs (IND-I5-04) : cibles de fuzz/, voir fuzz/README.md.
#
#   tools/fuzz.sh CIBLE [--duree SECONDES] [--jobs N] [--corpus DOSSIER]
#   tools/fuzz.sh --toutes [--duree SECONDES] [--jobs N] [--corpus DOSSIER]
#   tools/fuzz.sh --construit          compile les enveloppes, sans rien lancer
#   tools/fuzz.sh --liste              noms des cibles
#   tools/fuzz.sh --essais             essais stables des cibles (toute plateforme, hors ligne)
#
# CIBLE et --toutes : Linux, cargo-fuzz et une chaîne nightly (VQ_FUZZ_NIGHTLY, « nightly » par
# défaut). --duree : durée par cible, 60 s par défaut. --jobs : processus de fuzzing, 1 par défaut.
# --corpus : dossier des corpus de travail (un sous-dossier par cible), fuzz/corpus par défaut ; les
# graines de fuzz/graines sont lues en plus, jamais modifiées. Les entrées fautives vont dans
# fuzz/artifacts/CIBLE. Avec --toutes, une cible fautive n'arrête pas les autres.
#
# Bilan : fuzz/artifacts/bilan-DATE.tsv (cible, code, durée, exécutions, couverture, entrées du
# corpus, entrées fautives) et un journal par cible à côté. Code de retour : 0 sans entrée fautive,
# 1 sinon, 2 si l'outillage manque ou si une construction échoue, 64 pour une option inconnue.
set -uo pipefail

ici="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
depot="$(cd "$ici/.." && pwd)"
fuzz="$depot/fuzz"
cible="" mode="une" duree=60 jobs=1 corpus="$fuzz/corpus"
entier() { case "$1" in ''|*[!0-9]*|0) echo "$2 : entier positif attendu" >&2; exit 64 ;; esac; }
while [ $# -gt 0 ]; do
  case "$1" in
    --toutes|--construit|--liste|--essais) mode="${1#--}"; shift ;;
    --duree) duree="${2:-}"; entier "$duree" --duree; shift 2 ;;
    --jobs) jobs="${2:-}"; entier "$jobs" --jobs; shift 2 ;;
    --corpus) corpus="${2:?--corpus : dossier attendu}"; shift 2 ;;
    -h|--help) sed -n '2,/^set -uo/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//'; exit 0 ;;
    -*) echo "option inconnue : $1" >&2; exit 64 ;;
    *) [ -z "$cible" ] || { echo "une seule cible à la fois : $1" >&2; exit 64; }; cible="$1"; shift ;;
  esac
done

cibles=()
for f in "$fuzz"/fuzz_targets/*.rs; do
  n="${f##*/}"; cibles+=("${n%.rs}")
done
if [ "$mode" = liste ]; then printf '%s\n' "${cibles[@]}"; exit 0; fi

# Le verrou de la racine fixe les versions ; cargo n'y ajoute que ce qui manque (libfuzzer-sys et ses
# dépendances pour les enveloppes, rien pour les cibles).
verrou() { [ -f "$1/Cargo.lock" ] || cp "$depot/Cargo.lock" "$1/Cargo.lock"; }

if [ "$mode" = essais ]; then
  # shellcheck disable=SC1091
  source "$ici/env.sh" > /dev/null 2>&1 || true
  verrou "$fuzz/cibles"
  cd "$fuzz/cibles" || exit 2
  exec cargo test --offline -- --nocapture --test-threads=1
fi

if [ "$mode" = une ]; then
  [ -n "$cible" ] || { echo "cible attendue ; --liste les donne, --help l'usage" >&2; exit 64; }
  [ -f "$fuzz/fuzz_targets/$cible.rs" ] || { echo "cible inconnue : $cible" >&2; exit 64; }
  cibles=("$cible")
elif [ -n "$cible" ]; then
  echo "cible $cible donnée avec --$mode" >&2; exit 64
fi
[ "$(uname -s)" = Linux ] || { echo "fuzzing guidé : Linux seulement (--essais marche partout)" >&2; exit 2; }
nightly="${VQ_FUZZ_NIGHTLY:-nightly}"
cargo "+$nightly" fuzz --version > /dev/null 2>&1 \
  || { echo "cargo-fuzz ou la chaîne $nightly manque : voir fuzz/README.md" >&2; exit 2; }
verrou "$fuzz"
# Un seul fil pour rayon : exécutions reproductibles et couverture stable.
export RAYON_NUM_THREADS=1
cd "$depot" || exit 2

# Une construction en échec arrête tout : ce n'est pas une entrée fautive.
for c in "${cibles[@]}"; do
  echo "== construction : $c"
  cargo "+$nightly" fuzz build --release "$c" || { echo "construction de $c en échec" >&2; exit 2; }
done
[ "$mode" != construit ] || exit 0

# Plus longue entrée utile d'une cible (table CIBLES de fuzz/cibles/src/lib.rs).
longueur() { sed -n "s/.*\"$1\", \([0-9]*\);.*/\1/p" "$fuzz/cibles/src/lib.rs"; }
fautives() { find "$fuzz/artifacts/$1" -type f 2> /dev/null | wc -l | tr -d ' '; }

sortie="$fuzz/artifacts"
mkdir -p "$sortie" || exit 2
jour="$(date -u +%Y%m%dT%H%M%SZ)"
bilan="$sortie/bilan-$jour.tsv"
printf 'cible\tcode\tduree_s\texecutions\tcouverture\tcorpus\tfautives_nouvelles\tfautives_total\n' > "$bilan"
mauvais=0
for c in "${cibles[@]}"; do
  journal="$sortie/$c-$jour.log"
  mkdir -p "$corpus/$c" || exit 2
  avant="$(fautives "$c")"
  echo "== $c : $duree s, $jobs processus, journal $journal"
  t0="$(date +%s)"
  # -timeout : une entrée de plus de 60 s est fautive ; -rss_limit_mb et -malloc_limit_mb : une
  # allocation sans borne aussi. Le corpus de travail est écrit, les graines sont seulement lues.
  options=(-max_total_time="$duree" -max_len="$(longueur "$c")" -timeout=60
    -rss_limit_mb=2048 -malloc_limit_mb=512 -print_final_stats=1)
  # Plusieurs processus : mode « fork » de libFuzzer, qui continue après une entrée fautive.
  [ "$jobs" = 1 ] || options+=(-fork="$jobs" -ignore_crashes=1 -ignore_ooms=1 -ignore_timeouts=1)
  cargo "+$nightly" fuzz run --release "$c" "$corpus/$c" "$fuzz/graines/$c" -- "${options[@]}" \
    > "$journal" 2>&1
  code=$?
  t1="$(date +%s)"
  # Exécutions : statistique finale, sinon numéro de la dernière ligne « #N ».
  n="$(sed -n 's/^stat::number_of_executed_units: *//p' "$journal" | tail -1)"
  [ -n "$n" ] || n="$(sed -n 's/^#\([0-9]*\)[^0-9].*/\1/p' "$journal" | tail -1)"
  cov="$(sed -n 's/.* cov: \([0-9]*\).*/\1/p' "$journal" | tail -1)"
  garde="$(find "$corpus/$c" -type f | wc -l | tr -d ' ')"
  apres="$(fautives "$c")"
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$c" "$code" "$((t1 - t0))" "${n:-?}" "${cov:-?}" \
    "$garde" "$((apres - avant))" "$apres" >> "$bilan"
  if [ "$code" != 0 ] || [ "$apres" != "$avant" ]; then
    mauvais=1
    echo "   code $code, $((apres - avant)) entrée(s) fautive(s) ; fin du journal :"
    tail -n 25 "$journal"
  fi
done
echo; echo "== bilan : $bilan"; cat "$bilan"
exit "$mauvais"
