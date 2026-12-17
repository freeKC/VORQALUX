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
verif "décisions du 2026-12-10 : aucune décision LIBRE ouverte" 0 "dont décisions LIBRES ouvertes : 0" -- PY "$ICI/geler_registre_H.py" --controler
verif "critère : réduction du temps médian ≥ 15 % au registre" 0 "^0.15 reduction_15 b_depuis_origine" -- PY -c 'import json, sys; r = json.load(open(sys.argv[1], encoding="utf-8")); d = {x["cle"]: x.get("choix") for x in r["decisions_avant_gel"]}; print(r["volet_A"]["regles"]["reduction_mediane_min"], d["gain_A"], d["chronometre_critere"])' "$DEPOT/docs/reports/data/h_seance/registre_H_projet.json"
# Contrôles des choix (M1) et champs à renseigner, sur une copie modifiée du projet en mémoire.
CTRL='import importlib.util, sys
s = importlib.util.spec_from_file_location("g", sys.argv[1]); m = importlib.util.module_from_spec(s); s.loader.exec_module(m)
p = m.lire_json(m.depot(m.REL_PROJET))
cas = sys.argv[2]
if cas == "gain": p["volet_A"]["regles"]["reduction_mediane_min"] = 0.13
if cas == "chrono": p["volet_A"]["chronometres"]["b_depuis_origine"]["role"] = "information"
if cas == "a_renseigner":
    v = p["volet_B"]["decodages"]["variante_purete_070"]; v["commande"] = "À RENSEIGNER AVANT LE GEL"
if cas == "origine": p["volet_A"]["chronometres"]["a_total_utilisateur"]["definition"] = "de la caméra prête au fichier"
if cas == "sans_QB2b": del p["volet_B"]["questions"]["QB2b"]
if cas == "budget":
    c = p["volet_A"]["commande_essai"]; i = c.index("--budget-fils"); del c[i:i + 2]
print("\n".join(m.controler(p, exiger_decisions=True)))'
verif "variante 0,70 renseignée au registre : aucun champ à renseigner" 1 "^0$" -- bash -c 'python -I -B -X utf8 -c "$1" "$2" tel | grep -c RENSEIGNER' bash "$CTRL" "$ICI/geler_registre_H.py"
verif "champ remis « à renseigner » : gel refusé" 0 "À RENSEIGNER AVANT LE GEL.*variante_purete_070/commande" -- PY -c "$CTRL" "$ICI/geler_registre_H.py" a_renseigner
verif "variante 0,70 : commande et empreinte figées au registre" 0 "c_prise_purete.sh.*98dfee28248ff44614465adbfd05d11f12fed55db597d7e06394c42ee63521c1" -- PY -c 'import json, sys; v = json.load(open(sys.argv[1], encoding="utf-8"))["volet_B"]["decodages"]["variante_purete_070"]; print(v["commande"], v["sha256_variante"])' "$DEPOT/docs/reports/data/h_seance/registre_H_projet.json"
verif "origine du temps total non suivie par sa définition : refusée (M1)" 0 "décision origine_chronometre_total" -- PY -c "$CTRL" "$ICI/geler_registre_H.py" origine
verif "réduction 13 % au lieu de 15 % : refusée (M1)" 0 "décision gain_A" -- PY -c "$CTRL" "$ICI/geler_registre_H.py" gain
verif "chronomètre du critère non suivi : refusé (M1)" 0 "décision chronometre_critere" -- PY -c "$CTRL" "$ICI/geler_registre_H.py" chrono
verif "QB2b absente : refusée" 0 "critère QB2b absent" -- PY -c "$CTRL" "$ICI/geler_registre_H.py" sans_QB2b
verif "K1 : budget de fils : R et M à 18 ≤ --budget-fils 18 au registre" 0 "^18 18 18 10 10$" -- PY -c 'import importlib.util, sys
s = importlib.util.spec_from_file_location("g", sys.argv[1]); m = importlib.util.module_from_spec(s); s.loader.exec_module(m)
b, p = m.budget_fils(m.lire_json(m.depot(m.REL_PROJET))["volet_A"]); print(b, p["R"], p["M"], p["S"], p["P"])' "$ICI/geler_registre_H.py"
verif "K1 : sans --budget-fils, R et M refusés (16)" 0 "configuration M : 18 fils.*16" -- PY -c "$CTRL" "$ICI/geler_registre_H.py" budget
# K5 : écarts admis et refusés entre le pré-gel et le projet du gel.
PREG='import importlib.util, json, sys
s = importlib.util.spec_from_file_location("g", sys.argv[1]); m = importlib.util.module_from_spec(s); s.loader.exec_module(m)
a = m.lire_json(m.depot(m.REL_PROJET)); b = json.loads(json.dumps(a))
for d in b["decisions_avant_gel"]:
    if d["cle"] == "duree_mesure_A": d["choix"] = "60"; d["decide_par"] = "règle"
    if d["cle"] == "bloc_A": d["choix"] = "repli"
b["volet_A"]["regles"]["secondes"] = 60
c = b["volet_A"]["commande_essai"]; c[c.index("--secondes") + 1] = "60"
cas = sys.argv[2]
if cas == "chrono":
    [d for d in b["decisions_avant_gel"] if d["cle"] == "chronometre_critere"][0]["choix"] = "a_total_utilisateur"
if cas == "seuil": b["volet_A"]["regles"]["reduction_mediane_min"] = 0.10
if cas == "prediction": b["volet_A"]["predictions"][0]["enonce"] = "autre"
if cas == "budget": c[c.index("--budget-fils") + 1] = "20"
e = m.ecarts_pregel(a, b); print(len(e)); print("\n".join(e))'
verif "K5 : seuls les champs mécaniques ont changé : admis" 0 "^0$" -- PY -c "$PREG" "$ICI/geler_registre_H.py" aucun
verif "K5 : chronomètre du critère changé après le pré-gel : refusé" 0 "chronometre_critere/choix changé depuis le pré-gel" -- PY -c "$PREG" "$ICI/geler_registre_H.py" chrono
verif "K5 : seuil de réduction changé après le pré-gel : refusé" 0 "reduction_mediane_min changé depuis le pré-gel" -- PY -c "$PREG" "$ICI/geler_registre_H.py" seuil
verif "K5 : prédiction changée après le pré-gel : refusée" 0 "predictions/0/enonce changé" -- PY -c "$PREG" "$ICI/geler_registre_H.py" prediction
verif "K5 : autre argument de la commande changé : refusé" 0 "commande_essai/.* changé depuis le pré-gel" -- PY -c "$PREG" "$ICI/geler_registre_H.py" budget
verif "fichiers = registre G" 0 "f6b642dee9eacee2" -- PY "$ICI/geler_registre_H.py" --sha256-fichiers
verif "analyse du volet A : autotest" 0 "tout passe" -- PY "$ICI/analyse_H_A.py" --autotest
G=$DEPOT/docs/reports/data/g_seance_20261206/E20261206-223329-GC
verif "admission par type sur G : GC-E3 au point 1" 0 "GC-E3 \(exit_code 4\) : point 1 : exit_code 4" -- PY "$ICI/admission_par_type.py" "$G/GC-E3" --plateforme-verdict oui --information
verif "admission par type sur G : à la lettre, rien d'admis" 0 "states_disagree_chain absent" -- PY "$ICI/admission_par_type.py" "$G/GC-E1" --plateforme-verdict oui

echo "== préparation simulée (arbre RÉEL du dépôt, ou clone au projet du pré-gel si les décisions mécaniques y sont fixées)"
# Après la mise en route, le projet réel porte ses décisions mécaniques fixées (bloc_A, duree_mesure_A) : les
# contrôles d'avant la mise en route se rejouent alors, tous, sur un clone jetable du dépôt portant le projet du
# pré-gel (décisions mécaniques rouvertes) et les outils de l'arbre de travail ; avant, sur l'arbre réel.
OUTILS=$ICI
if PY -c 'import json, sys; p = json.load(open(sys.argv[1], encoding="utf-8"))
sys.exit(0 if any(d.get("mecanique") and d.get("choix") is not None for d in p["decisions_avant_gel"]) else 1)' \
   "$DEPOT/docs/reports/data/h_seance/registre_H_projet.json"; then
  AV=$T/depot_avant
  C=$(git -C "$DEPOT" log -1 --format=%H -- docs/reports/data/h_seance/pregel_H.json)
  if git clone -q --shared "$DEPOT" "$AV" && git -C "$DEPOT" show "$C:docs/reports/data/h_seance/registre_H_projet.json" \
       > "$AV/docs/reports/data/h_seance/registre_H_projet.json" && cp "$ICI"/*.py "$ICI"/*.sh "$AV/lab/tools/seanceH/"; then
    OUTILS=$(cygpath -m "$AV/lab/tools/seanceH" 2> /dev/null || echo "$AV/lab/tools/seanceH")
    echo "   (décisions mécaniques déjà fixées au projet réel : contrôles rejoués sur le projet du pré-gel, commit ${C:0:7}, clone $AV)"
  else
    ko=$((ko + 1)); echo "   ÉCHEC : clone de travail au projet du pré-gel impossible ($AV)"
  fi
fi
S=$T/seance
verif "construire --simulation" 0 "SIMULATION" -- bash "$OUTILS/preparer_seance_H.sh" construire --seance "$S" --simulation
verif "construire refuse un dossier déjà construit" 1 "dossier de séance neuf" -- bash "$OUTILS/preparer_seance_H.sh" construire --seance "$S" --simulation
verif "gel refusé : décisions mécaniques non encore fixées (mise en route)" 1 "décision OUVERTE duree_mesure_A" -- PY "$OUTILS/geler_registre_H.py" --figer --seance "$S" --sortie "$T/figer_essai.json"
verif "gel refusé : binaires de simulation" 1 "binaires de SIMULATION" -- PY "$OUTILS/geler_registre_H.py" --figer --seance "$S" --sortie "$T/figer_essai.json"
printf '{"statut": "FIGÉ"}\n' > "$T/deja.json"
verif "gel refuse d'écraser un registre existant" 1 "jamais écrasé" -- PY "$OUTILS/geler_registre_H.py" --figer --seance "$S" --sortie "$T/deja.json"
verif "provisoire refusé dans le dépôt" 2 "hors du dépôt" -- PY "$OUTILS/geler_registre_H.py" --provisoire --seance "$S"
verif "finaliser --simulation" 0 "prêt" -- bash "$OUTILS/preparer_seance_H.sh" finaliser --seance "$S" --simulation --serie FAUX0000000
verif "finaliser sans registre figé refusé" 3 "registre" -- bash "$OUTILS/preparer_seance_H.sh" finaliser --seance "$S"
verif "K5 : pré-gel écrit (hors dépôt pour l'essai)" 0 "pré-gel : .* écrit" -- PY "$OUTILS/geler_registre_H.py" --pre-geler --pregel "$T/pregel.json" --sans-sources
verif "K5 : pré-gel jamais écrasé" 1 "jamais écrasé" -- PY "$OUTILS/geler_registre_H.py" --pre-geler --pregel "$T/pregel.json" --sans-sources
# Mise en route fabriquée (rapports factices, aucune mesure) : combinaison tenue, R en 35 s : principal, D = 60.
MER=$S/mise_en_route
mkdir -p "$MER/c" "$MER/r" "$MER/m"
printf 'ordre\tbloc\tconfig\tid\tcompte\tclasse\n1\tmise_en_route\tcapture\tc\tmise_en_route\t-\n2\tmise_en_route\tR\tr\tmise_en_route\t-\n3\tmise_en_route\tM\tm\tmise_en_route\t-\n' > "$MER/essais.tsv"
for e in c r m; do
  printf '{"etat": "termine", "plan_tenu": true, "erreurs": [], "visee": {"etat": "visee", "temps_jusqu_au_fichier_s": 35.0, "origine_s": 7.0, "depart_s": 6.8, "attente_visee_s": 3.0, "veille_source_de_visee": {"exemptee": true}}, "decodage": {"bilan": {"statut": "PASS", "conforme_attendu": true}}}\n' > "$MER/$e/rapport.json"
done
verif "K10 : --appliquer-mise-en-route écrit bloc, durée, secondes (projet hors dépôt)" 0 "bloc_A = principal, duree_mesure_A = 60" -- PY "$OUTILS/geler_registre_H.py" --appliquer-mise-en-route --seance "$S" --projet-sortie "$T/projet_applique.json"
verif "K10 : regles.secondes et --secondes alignés sur D = 60" 0 "^60 60 60 principal$" -- PY -c 'import json, sys; r = json.load(open(sys.argv[1], encoding="utf-8")); c = r["volet_A"]["commande_essai"]; d = {x["cle"]: x["choix"] for x in r["decisions_avant_gel"]}
print(r["volet_A"]["regles"]["secondes"], c[c.index("--secondes") + 1], d["duree_mesure_A"], d["bloc_A"])' "$T/projet_applique.json"
PY -c 'import json, sys; p = json.load(open(sys.argv[1], encoding="utf-8")); [d for d in p["projet"]["decisions_avant_gel"] if d["cle"] == "chronometre_critere"][0]["choix"] = "a_total_utilisateur"; json.dump(p, open(sys.argv[2], "w", encoding="utf-8"), ensure_ascii=False)' "$T/pregel.json" "$T/pregel_modifie.json"
verif "K5 : gel refusé : projet différent du pré-gel" 1 "chronometre_critere/choix changé depuis le pré-gel" -- PY "$OUTILS/geler_registre_H.py" --figer --seance "$S" --pregel "$T/pregel_modifie.json" --sortie "$T/figer_k5.json"
verif "K5 : gel refusé : choix mécanique différent de la règle de mise en route" 1 "duree_mesure_A = None ≠ règle écrite appliquée à la mise en route \(60\)" -- PY "$OUTILS/geler_registre_H.py" --figer --seance "$S" --pregel "$T/pregel.json" --sortie "$T/figer_k5.json"
verif "K5 : gel refusé sans pré-gel" 1 "pré-gel absent" -- PY "$OUTILS/geler_registre_H.py" --figer --seance "$S" --pregel "$T/absent.json" --sortie "$T/figer_k5.json"
rm -rf "$MER"
verif "chemin à espace refusé" 2 "SANS espace" -- bash "$OUTILS/preparer_seance_H.sh" construire --seance "$T/a b" --simulation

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
verif "K1 : budget de fils 18 transmis à R et M" 0 "H-pri-1-R.*vq_budget_fils 18|vq_budget_fils 18.*H-pri-1-R" -- grep -h "am start" "$S/volet_A-principal-dry-run/journal.txt"
verif "relance refusée" 1 "existe déjà" -- bouchon comparaison_A principal
export VQ_H_CLASSES=technique,reussi,reussi,technique VQ_H_SUFFIXE=t1
verif "deux échecs techniques de suite de R : arrêt (30)" 30 "deux échecs techniques de suite pour R" -- bouchon comparaison_A principal
export VQ_H_CLASSES=reussi,refuse VQ_H_SUFFIXE=t2
verif "essai refusé : arrêt (31)" 31 "REFUSÉ" -- bouchon comparaison_A principal
export VQ_H_CLASSES=reussi,reussi,reussi,reussi VQ_H_SUFFIXE=bis
verif "reprise déclarée --depuis 5" 0 "essais 5 à 8 faits" -- bouchon comparaison_A principal --depuis 5
unset VQ_H_CLASSES VQ_H_SUFFIXE
verif "K4 : analyse d'un seul bloc quand d'autres existent : refusée" 3 "une seule famille.*oubliés" -- PY "$ICI/analyse_H_A.py" --volet "$S/volet_A-principal" --registre "$S/registre_H.json"
verif "K4 : analyse_A passe TOUS les blocs de la séance" 0 "TOUS les blocs du volet A \(4\)" -- bouchon analyse_A courte
verif "K12 : nettoyer_H (mc_rx_phone.sh clean)" 0 "nettoyer_H : .* ; code 0" -- bouchon nettoyer_H
verif "place : 6 Gio, variante courte au plus" 0 "COURTE au plus" -- env VQ_H_LIBRE_GIO=6 bash -c '. "$1/env_H.sh" > /dev/null && place_H' bash "$S"
verif "place : 3 Gio, volet B retiré" 4 "RETIRÉ" -- env VQ_H_LIBRE_GIO=3 bash -c '. "$1/env_H.sh" > /dev/null && place_H' bash "$S"
verif "annonces dites" 0 "Essai 2 sur 8. Visez l'écran." -- cat "$T/voix.txt"
verif "decoder_B imprime les commandes" 0 "ff1-run --capture" -- conduite decoder_B HB-E5-1
echo "test_seance_H : $ok réussis, $ko en échec ; dossier $T ; code $([ "$ko" = 0 ] && echo 0 || echo 1)"
[ "$ko" = 0 ]
