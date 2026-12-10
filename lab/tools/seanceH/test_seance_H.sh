#!/usr/bin/env bash
# Essai À BLANC des outils de la séance H : aucune construction, aucun adb réel (faux adb du dépôt),
# aucune voix (phrases écrites dans un fichier), aucune émission lancée (jamais de « go »), aucune fenêtre.
# Couvre aussi, par un faux git (VQ_H_GIT), l'arbre PROPRE (relecture B1) et un HEAD avancé après le commit du
# registre (relecture B2), ainsi que les règles du pilote du volet A (reprise, arrêts) et l'analyse figée.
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
# Chemin MIXTE (C:/…) une fois pour toutes : Python natif ne résout pas les chemins MSYS (/tmp/…).
T=$(cd "$T" && pwd)
T=$(cygpath -m "$T" 2> /dev/null || echo "$T")
ok=0 ko=0
verif() { # verif <libellé> <codes attendus a|b> <motif (regex étendue)> -- commande…
  local lib=$1 att=$2 motif=$3 out rc=0
  shift 4
  out=$("$@" 2>&1) || rc=$?
  if [[ "|$att|" == *"|$rc|"* ]] && grep -Eq -- "$motif" <<<"$out"; then ok=$((ok + 1)); echo "   réussi : $lib"
  else ko=$((ko + 1)); echo "   ÉCHEC : $lib (code $rc, attendu $att ; motif « $motif »)"; printf '%s\n' "$out" | tail -5 | sed 's/^/      /'; fi
}
PY() { python -I -B -X utf8 "$@"; }

echo "== plan, registre, analyse figée, règle d'admission"
verif "plan à jour" 0 "à jour" -- PY "$ICI/plan_h.py" --check
verif "projet conforme" 0 "conforme" -- PY "$ICI/geler_registre_H.py" --controler
verif "fichiers = registre G" 0 "f6b642dee9eacee2" -- PY "$ICI/geler_registre_H.py" --sha256-fichiers
verif "analyse du volet A : autotest" 0 "tout passe" -- PY "$ICI/analyse_H_A.py" --autotest
G=$DEPOT/docs/reports/data/g_seance_20261206/E20261206-223329-GC
verif "admission par type sur G : GC-E3 au point 1" 0 "GC-E3 \(exit_code 4\) : point 1 : exit_code 4" -- PY "$ICI/admission_par_type.py" "$G/GC-E3" --plateforme-verdict oui --information
verif "admission par type sur G : à la lettre, rien d'admis" 0 "states_disagree_chain absent" -- PY "$ICI/admission_par_type.py" "$G/GC-E1" --plateforme-verdict oui

echo "== préparation simulée (lit l'arbre RÉEL du dépôt, modifié ou non : les refus attendus n'en dépendent pas)"
S=$T/seance
verif "construire --simulation" 0 "SIMULATION" -- bash "$ICI/preparer_seance_H.sh" construire --seance "$S" --simulation
verif "construire refuse un dossier déjà construit" 1 "dossier de séance neuf" -- bash "$ICI/preparer_seance_H.sh" construire --seance "$S" --simulation
verif "gel refusé : décisions ouvertes" 1 "décision OUVERTE thermique_A" -- PY "$ICI/geler_registre_H.py" --figer --seance "$S" --sortie "$T/figer_essai.json"
verif "gel refusé : binaires de simulation" 1 "binaires de SIMULATION" -- PY "$ICI/geler_registre_H.py" --figer --seance "$S" --sortie "$T/figer_essai.json"
printf '{"statut": "FIGÉ"}\n' > "$T/deja.json"
verif "gel refuse d'écraser un registre existant" 1 "jamais écrasé" -- PY "$ICI/geler_registre_H.py" --figer --seance "$S" --sortie "$T/deja.json"
verif "provisoire refusé dans le dépôt" 2 "hors du dépôt" -- PY "$ICI/geler_registre_H.py" --provisoire --seance "$S"
verif "finaliser --simulation" 0 "prêt" -- bash "$ICI/preparer_seance_H.sh" finaliser --seance "$S" --simulation --serie FAUX0000000
verif "finaliser sans registre figé refusé" 3 "registre" -- bash "$ICI/preparer_seance_H.sh" finaliser --seance "$S"
verif "chemin à espace refusé" 2 "SANS espace" -- bash "$ICI/preparer_seance_H.sh" construire --seance "$T/a b" --simulation

echo "== faux git : arbre propre (B1), HEAD avancé (B2)"
cat > "$T/faux_git.sh" <<'EOF'
#!/usr/bin/env bash
a=("$@")
[ "${1:-}" = -C ] && shift 2
case "${1:-}" in
  status) exit 0 ;;
  merge-base) exit 0 ;;
  diff) [ -n "${FAUX_DIFF:-}" ] && echo "$FAUX_DIFF"; exit 0 ;;
  rev-parse)
    if [ -n "${FAUX_HEAD:-}" ] && [[ " $* " == *" HEAD "* ]]; then
      if [[ " $* " == *" --short "* ]]; then echo "${FAUX_HEAD:0:7}"; else echo "$FAUX_HEAD"; fi; exit 0
    fi ;;
esac
exec git "${a[@]}"
EOF
export VQ_H_GIT=$T/faux_git.sh
A=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa B=bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb C=cccccccccccccccccccccccccccccccccccccccc
S2=$T/seance_propre
verif "B1 : construire sur arbre PROPRE (ne quitte plus en silence)" 0 "arbre propre" -- env FAUX_HEAD=$A bash "$ICI/preparer_seance_H.sh" construire --seance "$S2" --simulation
verif "B2 : registre provisoire au commit B (binaires au commit A, seul le projet change)" 0 "PROVISOIRE" -- env FAUX_HEAD=$B python -I -B -X utf8 "$ICI/geler_registre_H.py" --provisoire --seance "$S2" --sortie "$S2/reg.json"
verif "B2 : vérification après un commit de plus (HEAD = C)" 0 "tout concorde" -- env FAUX_HEAD=$C python -I -B -X utf8 "$ICI/geler_registre_H.py" --verifier --registre "$S2/reg.json" --seance "$S2"
verif "B2 : chemin suivi changé depuis la construction : refus" 1 "chemins suivis changés" -- env FAUX_HEAD=$C FAUX_DIFF=crates/fast/src/front.rs python -I -B -X utf8 "$ICI/geler_registre_H.py" --verifier --registre "$S2/reg.json" --seance "$S2"
verif "finaliser --mise-en-route sur arbre propre : registre provisoire" "0|3" "tout concorde" -- env FAUX_HEAD=$C VQ_H_LIBRE_GIO=50 bash "$ICI/preparer_seance_H.sh" finaliser --seance "$S2" --mise-en-route --simulation --serie FAUX0000000
unset VQ_H_GIT

echo "== conduite (env_H.sh sourcé, voix dans un fichier, faux adb, essais simulés)"
export VQ_G_VOIX_FICHIER=$T/voix.txt VQ_H_DRY=1 VQ_H_FAKE_ADB=$DEPOT/apps/android/tools/fake_adb_mc.sh
conduite() { bash -c '. "$1/env_H.sh" > /dev/null && shift && "$@"' bash "$S" "$@"; }
bouchon() { bash -c '. "$1/env_H.sh" > /dev/null && module_courant() { return 0; } && shift && "$@"' bash "$S" "$@"; }
verif "emission_H sans go : rien lancé" "3|25" "RIEN lancé|rien n.est lancé" -- conduite emission_H A
verif "emission_H usage" 2 "code 2" -- conduite emission_H X
verif "module_courant sans émission" 29 "aucune émission" -- conduite module_courant 20 gA_12m.bin
mkdir -p "$S/emissions/E-faux"
printf 'E-faux\n' > "$S/emission_courante"
printf '{"module": 32, "file": {"name": "gC_512k.bin"}}\n' > "$S/emissions/E-faux/emission.json"
verif "module_courant : module différent" 29 "≠ attendu" -- conduite module_courant 20 gC_512k.bin
verif "module_courant : émission non vivante" 29 "pas VIVANTE" -- conduite module_courant 32 gC_512k.bin
verif "cap_H refuse sans émission conforme" 29 "RIEN n'est filmé" -- conduite cap_H HB-E5-1
verif "cadrer_H : étape inconnue" 2 "absente du plan" -- conduite cadrer_H HB-XX
verif "comparaison_A refusée en phase de mise en route (rien de compté)" 32 "MISE EN ROUTE" -- \
  bash -c '. "$1/env_H.sh" > /dev/null && VQ_H_DRY=0 VQ_H_SIMULATION=0 VQ_H_PHASE=mise_en_route comparaison_A principal' bash "$S"
verif "mise_en_route_A courte : capture seule puis R et M" 0 "3 essais NE COMPTANT PAS" -- bouchon mise_en_route_A courte
verif "mise en route : combinaison de tailles demandée" 0 "vq_tailles 1920x1080,3840x2160" -- grep -h "am start" "$S/mise_en_route-dry-run/journal.txt"
export VQ_H_CLASSES=reussi,reussi,jamais_vise,reussi,reussi,reussi,reussi,reussi,reussi
verif "bloc principal : 8 essais, un « jamais visé » refait une fois" 0 "essais 1 à 8 faits" -- bouchon comparaison_A principal
verif "ordre R M M R R M M R et reprise dans essais.tsv" 0 "^3.principal.M.H-pri-3-M-reprise.oui.reussi" -- cat "$S/volet_A-principal/essais.tsv"
verif "fils et tailles de M transmis" 0 "vq_fils 4,4.*|vq_tailles 1920x1080,3840x2160" -- grep -h "H-pri-2-M" "$S/volet_A-principal-dry-run/journal.txt"
verif "relance refusée" 1 "existe déjà" -- bouchon comparaison_A principal
export VQ_H_CLASSES=technique,reussi,reussi,technique VQ_H_SUFFIXE=t1
verif "deux échecs techniques de suite de R : arrêt (30)" 30 "deux échecs techniques de suite pour R" -- bouchon comparaison_A principal
export VQ_H_CLASSES=reussi,refuse VQ_H_SUFFIXE=t2
verif "essai refusé : arrêt (31)" 31 "REFUSÉ" -- bouchon comparaison_A principal
export VQ_H_CLASSES=reussi,reussi,reussi,reussi VQ_H_SUFFIXE=bis
verif "reprise déclarée --depuis 5" 0 "essais 5 à 8 faits" -- bouchon comparaison_A principal --depuis 5
unset VQ_H_CLASSES VQ_H_SUFFIXE
verif "place : 6 Gio, variante courte au plus" 0 "COURTE au plus" -- env VQ_H_LIBRE_GIO=6 bash -c '. "$1/env_H.sh" > /dev/null && place_H' bash "$S"
verif "place : 3 Gio, volet B retiré" 4 "RETIRÉ" -- env VQ_H_LIBRE_GIO=3 bash -c '. "$1/env_H.sh" > /dev/null && place_H' bash "$S"
verif "annonces dites" 0 "Essai 2 sur 8 : principal 4 K et grand-angle" -- cat "$T/voix.txt"
verif "decoder_B imprime les commandes" 0 "ff1-run --capture" -- conduite decoder_B HB-E5-1
echo "test_seance_H : $ok réussis, $ko en échec ; dossier $T ; code $([ "$ko" = 0 ] && echo 0 || echo 1)"
[ "$ko" = 0 ]
