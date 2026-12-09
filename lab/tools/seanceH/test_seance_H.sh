#!/usr/bin/env bash
# Essai À BLANC des outils de la séance H : aucune construction, aucun adb réel (faux adb du dépôt),
# aucune voix (phrases écrites dans un fichier), aucune émission lancée (jamais de « go »), aucune fenêtre.
# Usage : bash lab/tools/seanceH/test_seance_H.sh [DOSSIER_TEMPORAIRE]   (défaut : mktemp -d)
# Dernière ligne : « test_seance_H : N réussis, M en échec ; code 0|1 ».
set -uo pipefail
export MSYS_NO_PATHCONV=1
ICI=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
DEPOT=$(cd "$ICI/../../.." && pwd)
ICI=$(cygpath -m "$ICI" 2> /dev/null || echo "$ICI")
DEPOT=$(cygpath -m "$DEPOT" 2> /dev/null || echo "$DEPOT")
T=${1:-$(mktemp -d)}
mkdir -p "$T"
ok=0 ko=0
verif() { # verif <libellé> <code attendu> <motif attendu dans la sortie> -- commande…
  local lib=$1 att=$2 motif=$3 out rc=0
  shift 4
  out=$("$@" 2>&1) || rc=$?
  if [[ "|$att|" == *"|$rc|"* ]] && grep -Eq -- "$motif" <<<"$out"; then ok=$((ok + 1)); echo "   réussi : $lib"
  else ko=$((ko + 1)); echo "   ÉCHEC : $lib (code $rc, attendu $att ; motif « $motif »)"; printf '%s\n' "$out" | tail -5 | sed 's/^/      /'; fi
}
PY() { python -I -B -X utf8 "$@"; }

echo "== plan et registre"
verif "plan à jour" 0 "à jour" -- PY "$ICI/plan_h.py" --check
verif "projet conforme" 0 "conforme" -- PY "$ICI/geler_registre_H.py" --controler
verif "fichiers = registre G" 0 "f6b642dee9eacee2" -- PY "$ICI/geler_registre_H.py" --sha256-fichiers

echo "== préparation simulée"
S=$T/seance
verif "construire --simulation" 0 "SIMULATION" -- bash "$ICI/preparer_seance_H.sh" construire --seance "$S" --simulation
verif "construire refuse un dossier déjà construit" 1 "dossier de séance neuf" -- bash "$ICI/preparer_seance_H.sh" construire --seance "$S" --simulation
verif "gel refusé (décisions, simulation)" 1 "registre NON écrit" -- PY "$ICI/geler_registre_H.py" --figer --seance "$S"
verif "provisoire refusé dans le dépôt" 2 "hors du dépôt" -- PY "$ICI/geler_registre_H.py" --provisoire --seance "$S"
verif "finaliser --simulation" 0 "prêt" -- bash "$ICI/preparer_seance_H.sh" finaliser --seance "$S" --simulation --serie FAUX0000000
verif "finaliser sans registre figé refusé" 3 "registre" -- bash "$ICI/preparer_seance_H.sh" finaliser --seance "$S"
verif "chemin à espace refusé" 2 "SANS espace" -- bash "$ICI/preparer_seance_H.sh" construire --seance "$T/a b" --simulation

echo "== conduite (env_H.sh sourcé, voix dans un fichier)"
export VQ_G_VOIX_FICHIER=$T/voix.txt VQ_H_DRY=1 VQ_H_FAKE_ADB=$DEPOT/apps/android/tools/fake_adb_mc.sh
conduite() { bash -c '. "$1/env_H.sh" > /dev/null && shift && "$@"' bash "$S" "$@"; }
# Code 3 (rien lancé, « go » attendu) si l index d écran de session.env désigne l écran 3200 × 2000, 25 sinon : rien n est lancé dans les deux cas.
verif "emission_H sans go : rien lancé" "3|25" "RIEN lancé|rien n.est lancé" -- conduite emission_H A
verif "emission_H usage" 2 "code 2" -- conduite emission_H X
verif "module_courant sans émission" 29 "aucune émission" -- conduite module_courant 20 gA_12m.bin
# Émission factice (aucun processus) : module et fichier lus, « pas VIVANTE » attendu.
mkdir -p "$S/emissions/E-faux"
printf 'E-faux\n' > "$S/emission_courante"
printf '{"module": 32, "file": {"name": "gC_512k.bin"}}\n' > "$S/emissions/E-faux/emission.json"
verif "module_courant : module différent" 29 "≠ attendu" -- conduite module_courant 20 gC_512k.bin
verif "module_courant : émission non vivante" 29 "pas VIVANTE" -- conduite module_courant 32 gC_512k.bin
verif "cap_H refuse sans émission conforme" 29 "RIEN n'est filmé" -- conduite cap_H HB-E5-1
verif "cadrer_H : étape inconnue" 2 "absente du plan" -- conduite cadrer_H HB-XX
# comparaison_A : contrôle d'émission remplacé par un bouchon (l'émission n'existe pas), mc_rx_phone.sh en --dry-run.
bouchon() { bash -c '. "$1/env_H.sh" > /dev/null && module_courant() { echo "module_courant : bouchon ; code 0"; return 0; } && shift && "$@"' bash "$S" "$@"; }
verif "comparaison_A courte (dry-run, faux adb)" 0 "6 essais .2 répétitions." -- bouchon comparaison_A courte
verif "ordre alterné courte" 0 "natif-4k s1 s0s1 s0s1 s1 natif-4k" -- cat "$S/volet_A-dry-run/journal.txt"
verif "arguments du registre transmis" 0 "vq_horodatage" -- grep -h "am start" "$S/volet_A-dry-run/journal.txt"
verif "annonces dites par essai" 0 "Essai 6 sur 6 : caméra native 4 K" -- cat "$T/voix.txt"
verif "comparaison_A refuse une relance" 1 "existe déjà" -- bouchon comparaison_A courte
export VQ_H_SUFFIXE=bis
verif "comparaison_A complete (reprise déclarée)" 0 "12 essais .4 répétitions." -- bouchon comparaison_A complete
unset VQ_H_SUFFIXE
verif "decoder_B imprime les commandes" 0 "ff1-run --capture" -- conduite decoder_B HB-E5-1
echo "test_seance_H : $ok réussis, $ko en échec ; dossier $T ; code $([ "$ko" = 0 ] && echo 0 || echo 1)"
[ "$ko" = 0 ]
