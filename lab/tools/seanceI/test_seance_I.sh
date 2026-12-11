#!/usr/bin/env bash
# Essai À BLANC de la séance I : aucun téléphone (faux adb), aucune voix (phrases dans un fichier), aucune
# émission plein écran (jamais de « go »), aucune fenêtre ; émission vérifiée par le chemin HORS ÉCRAN.
# Déroule la séquence entière (préparation simulée, mise en route, blocs 1 et 2, dépouillement) et les arrêts.
# Usage : bash lab/tools/seanceI/test_seance_I.sh [DOSSIER_TEMPORAIRE]   (défaut : mktemp -d)
# Dernière ligne : « test_seance_I : N réussis, M en échec ; code 0|1 ».
set -uo pipefail
export MSYS_NO_PATHCONV=1
ICI=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
ICI=$(cygpath -m "$ICI" 2> /dev/null || echo "$ICI")
T=${1:-$(mktemp -d)}
mkdir -p "$T"
T=$(cd "$T" && pwd); T=$(cygpath -m "$T" 2> /dev/null || echo "$T")
ok=0 ko=0
verif() { # verif <libellé> <codes attendus a|b> <motif (regex étendue)> -- commande…
  local lib=$1 att=$2 motif=$3 out rc=0
  shift 4
  out=$("$@" 2>&1) || rc=$?
  if [[ "|$att|" == *"|$rc|"* ]] && grep -Eq -- "$motif" <<<"$out"; then ok=$((ok + 1)); echo "   réussi : $lib"
  else ko=$((ko + 1)); echo "   ÉCHEC : $lib (code $rc, attendu $att ; motif « $motif »)"; printf '%s\n' "$out" | tail -8 | sed 's/^/      /'; fi
}
PY() { python -I -B -X utf8 "$@"; }
# Garde-fou : aucun adb réel atteignable (SDK fictif), tout adb passe par le faux adb.
export ANDROID_HOME=$T/pas_de_sdk VQ_H_ADB=$ICI/faux_adb_I.sh FAKE_ROOT=$T/telephone VQ_I_DRY=1
export VQ_G_VOIX_FICHIER=$T/voix.txt VQ_G_COUNTDOWN=0
mkdir -p "$FAKE_ROOT"

echo "== registre et dépouillement"
verif "autotest de seance_I.py" 0 "tout passe" -- PY "$ICI/seance_I.py" --autotest
verif "projet conforme, décision bloc_2 ouverte" 0 "projet conforme ; décisions ouvertes : 1" -- PY "$ICI/seance_I.py" --controler

echo "== préparation simulée"
S=$T/seance
verif "binaires --simulation" 0 "prêt" -- bash "$ICI/preparer_seance_I.sh" binaires --seance "$S" --simulation
verif "gel refusé : décision ouverte ou binaires de simulation" 1 "gel REFUSÉ" -- PY "$ICI/seance_I.py" --figer --seance "$S" --sortie "$T/figer.json"
verif "provisoire refusé dans le dépôt" 2 "hors du dépôt" -- PY "$ICI/seance_I.py" --provisoire --seance "$S" --sortie "$ICI/x.json"
verif "finaliser --simulation" 0 "prêt" -- bash "$ICI/preparer_seance_I.sh" finaliser --seance "$S" --simulation
verif "chemin à espace refusé" 2 "SANS espace" -- bash "$ICI/preparer_seance_I.sh" binaires --seance "$T/a b" --simulation
conduite() { bash -c '. "$1/env_I.sh" > /dev/null && shift && "$@"' bash "$S" "$@"; }
# Émission « vivante » simulée : module_courant remplacé (aucune émission réelle n'est lancée).
bouchon() { bash -c '. "$1/env_I.sh" > /dev/null && module_courant() { return 0; } && shift && "$@"' bash "$S" "$@"; }

echo "== écran et émission (sans fenêtre)"
printf '[{"index":0,"width":1920,"height":1080,"refresh_hz_winit":75},{"index":2,"width":3200,"height":2000,"refresh_hz_exact":119.9,"refresh_hz_winit":120,"hdr_enabled":false}]\n' > "$T/ecrans1.json"
printf '[{"index":0,"width":1920,"height":1080},{"index":1,"width":1080,"height":1920}]\n' > "$T/ecrans0.json"
printf '[{"index":1,"width":3200,"height":2000},{"index":3,"width":3200,"height":2000}]\n' > "$T/ecrans2.json"
verif "ecran_I : index de la dalle dans la liste entière (2, non principal)" 0 "index 2 " -- env VQ_I_ECRANS_JSON="$T/ecrans1.json" bash -c '. "$1/env_I.sh" > /dev/null && ecran_I' bash "$S"
verif "ecran_I : dalle absente : refus" 25 "0 écran" -- env VQ_I_ECRANS_JSON="$T/ecrans0.json" bash -c '. "$1/env_I.sh" > /dev/null && ecran_I' bash "$S"
verif "ecran_I : deux dalles : refus" 25 "2 écran" -- env VQ_I_ECRANS_JSON="$T/ecrans2.json" bash -c '. "$1/env_I.sh" > /dev/null && ecran_I' bash "$S"
verif "emission_I sans écran : rien lancé" 25 "RIEN n'est lancé" -- env VQ_I_ECRANS_JSON="$T/ecrans0.json" bash -c '. "$1/env_I.sh" > /dev/null && emission_I' bash "$S"
verif "emission_I sans « go » : rien lancé" "3|25" "RIEN lancé|RIEN n'émet" -- env VQ_I_ECRANS_JSON="$T/ecrans1.json" bash -c '. "$1/env_I.sh" > /dev/null && emission_I' bash "$S"
if [ -n "$(sed -n 's/^\([0-9a-f]\{64\}\)  vorqalux-tx.exe$/\1/p' "$S/bin/SHA256SUMS.txt")" ] && ! grep -q DOUBLURE "$S/bin/vorqalux-tx.exe" 2> /dev/null; then
  verif "émission HORS ÉCRAN (même commande, 60 états, aucune fenêtre)" 0 "summary.json.* ; code 0" -- conduite emission_hors_ecran_I 60
else
  echo "   NOT RUN : émission hors écran (binaire de l'émetteur absent : doublure)"
fi
verif "module_courant sans émission : bloc refusé" 29 "absente" -- conduite bloc_I 1

echo "== séquence du jour (faux téléphone)"
verif "installer_I (faux adb)" 0 "installer_I : .* ; code 0" -- conduite installer_I
verif "accueil_I" 0 "accueil à" -- conduite accueil_I
verif "mise en route : P, pureté 0,7 appliquée" 0 "pureté 0,7 appliquée" -- env FAKE_I_SCENARIO=PASS:38 bash -c '. "$1/env_I.sh" > /dev/null && module_courant() { return 0; } && mise_en_route_I' bash "$S"
verif "vq_config transmis à l'application (am start)" 0 "--es vq_config '\{\"ruler_purity\":0.70\}'" -- grep -h "am start" "$S/mise_en_route/journal.txt"
verif "bloc 2 refusé tant que la décision bloc_2 est ouverte" 33 "bloc_2 du registre" -- bouchon bloc_I 2
rm -f "$FAKE_ROOT/compteur_I"
# Bloc 1 : D P P D P D D P ; l'essai 4 (D) n'est jamais visé puis refait.
export FAKE_I_SCENARIO=INCOMPLETE,PASS:41,PASS:45,JAMAIS,INCOMPLETE,PASS:39,PASS:86,INCOMPLETE,PASS:50
verif "bloc 1 : 8 essais, un « jamais visé » refait" 0 "essais 1 à 8 faits" -- bouchon bloc_I 1
verif "ordre D P P D P D D P et reprise dans essais.tsv" 0 "^4.1.D.I-b1-4-D-reprise.oui.non_reconstruit" -- cat "$S/bloc_1/essais.tsv"
verif "vq_config passé aux 4 essais P, à aucun des 5 essais D (reprise comprise)" 0 "^0 4 5$" -- bash -c 'echo "$(grep -h "adb shell am start.*I-b1-[0-9]-D" "$1" | grep -c "vq_config") $(grep -h "adb shell am start.*I-b1-[0-9]-P" "$1" | grep -c "vq_config ...ruler_purity.:0[.]70") $(grep -hc "adb shell am start.*I-b1-[0-9]-D" "$1")"' bash "$S/bloc_1/journal.txt"
verif "bloc 1 : 1280x720, 90 s, caméra native, fils 2,2, sans égaliseur" 0 "vq_capteurs natif --ei vq_secondes 90 --es vq_tailles 1280x720.*vq_fils 2,2" -- grep -h "am start.*I-b1-2-P" "$S/bloc_1/journal.txt"
verif "aucun égaliseur ni brut" 1 "^$" -- grep -hE "vq_egaliseur|vq_brut" "$S/bloc_1/journal.txt"
verif "relance du bloc refusée" 1 "existe déjà" -- bouchon bloc_I 1
PY - "$S/registre_I.json" <<'EOF'
import json, sys
r = json.load(open(sys.argv[1], encoding="utf-8"))
r["decisions_avant_gel"][0].update(choix="oui_si_temps", decide_par="essai à blanc")
json.dump(r, open(sys.argv[1], "w", encoding="utf-8"), ensure_ascii=False, indent=1)
EOF
rm -f "$FAKE_ROOT/compteur_I"
export FAKE_I_SCENARIO=PASS:22,PASS:24,PASS:21,PASS:25
verif "bloc 2 : 4 essais (décision oui_si_temps)" 0 "essais 1 à 4 faits" -- bouchon bloc_I 2
verif "bloc 2 : 1920x1080, 60 s" 0 "vq_secondes 60 --es vq_tailles 1920x1080" -- grep -h "am start.*I-b2-1-D" "$S/bloc_2/journal.txt"
verif "dépouillement : FAVORABLE (P 4/4 contre D 1/4)" 0 "VERDICT \(règle du registre\) : FAVORABLE" -- conduite depouiller_I
verif "dépouillement : pureté effective par essai (0.95 pour D, 0.7 pour P)" 0 "I-b1-1-D \| non_reconstruit \| 0.95/None.*" -- cat "$S/depouillement_I.txt"
verif "dépouillement : blocs par type, sauts, batterie" 0 "I-b1-2-P \| reussi \| 0.7/0.7 \| PASS \| 41.0 \| c2:3 0/0 c8:0 900/900 \| 640 \| 0 \| 1 \| 3 .*80 % 31.0" -- cat "$S/depouillement_I.txt"
verif "dépouillement JSON écrit" 0 "\"verdict\": \"FAVORABLE\"" -- cat "$S/depouillement_I.json"
verif "annonces dites (courtes)" 0 "Essai 2 sur 8. Visez l'écran." -- cat "$T/voix.txt"
verif "aucun numéro de série du faux téléphone dans la séance" 1 "^$" -- grep -rl --exclude-dir="gel-*" FAKE0SERIAL0123 "$S"

echo "== arrêts (seconde séance simulée)"
S=$T/seance2
bash "$ICI/preparer_seance_I.sh" binaires --seance "$S" --simulation > /dev/null 2>&1
bash "$ICI/preparer_seance_I.sh" finaliser --seance "$S" --simulation > /dev/null 2>&1
rm -f "$FAKE_ROOT/compteur_I"; rm -rf "$FAKE_ROOT/sdcard"
verif "mise en route : bibliothèque ancienne (pureté absente) : code 31" 31 "AUCUN bloc compté" -- env FAKE_I_SCENARIO=SANSPURETE:30 bash -c '. "$1/env_I.sh" > /dev/null && module_courant() { return 0; } && mise_en_route_I' bash "$S"
rm -f "$FAKE_ROOT/compteur_I"; rm -rf "$FAKE_ROOT/sdcard"
verif "bloc : pureté non appliquée à P : arrêt 31" 31 "pureté effective non conforme" -- env FAKE_I_SCENARIO=INCOMPLETE,SANSPURETE:40 VQ_I_SUFFIXE=t1 bash -c '. "$1/env_I.sh" > /dev/null && module_courant() { return 0; } && bloc_I 1' bash "$S"
rm -f "$FAKE_ROOT/compteur_I"; rm -rf "$FAKE_ROOT/sdcard"
verif "bloc : fichier FAUX et CRC faux : dépouillement DÉFAVORABLE" 0 "DÉFAVORABLE \(garde-fou" -- bash -c '. "$1/env_I.sh" > /dev/null && module_courant() { return 0; } && FAKE_I_SCENARIO=INCOMPLETE,CRC:40,PASS:41,FAUX,PASS:40,INCOMPLETE,INCOMPLETE,PASS:42 VQ_I_SUFFIXE=t2 bloc_I 1 > /dev/null; rm -rf "$1/bloc_1-t1"; depouiller_I' bash "$S"
verif "fichier faux classé « faux » (garde-fou G1)" 0 "I-b1-4-D \| faux" -- cat "$S/depouillement_I.txt"
echo "test_seance_I : $ok réussis, $ko en échec ; dossier $T ; code $([ "$ko" = 0 ] && echo 0 || echo 1)"
[ "$ko" = 0 ]
