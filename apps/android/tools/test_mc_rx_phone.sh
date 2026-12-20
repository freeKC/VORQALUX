#!/usr/bin/env bash
# Essai de research/tools/mc_rx_phone.sh contre le faux adb apps/android/tools/fake_adb_mc.sh (aucun
# téléphone, aucun réseau). Tout est écrit sous TEST_ROOT (défaut : ../work/wf/test-mc à côté du
# dépôt).
#
#   bash apps/android/tools/test_mc_rx_phone.sh [TEST_ROOT]
#
# Vérifie : --dry-run (intention imprimée, rien d'exécuté) ; usage (code 64) ; refus sans
# appareil, avec deux appareils ou sans APK (code 3) ; install ; découverte ; essai avec use
# cases ; essai avec panne injectée (redémarrage résumé) ; rapport en échec (code 4) ; campagne
# (12 essais, 16 avec pannes ; ni « mixte » ni « trio-uc ») ; protocole de visée, libellé,
# horodatage, `top` trié par CPU ; comparaison en ordre alterné avec répétitions et tableau ;
# enregistrement brut rapatrié puis effacé ; pull ; clean ; numéro de série absent de TOUTES les
# sorties et remplacé par le libellé S24PLUS-A.
set -uo pipefail
# Identifiant d'application par défaut des scripts (com.vorqalux.app.debug), quel que soit l'environnement.
unset VORQALUX_ANDROID_PKG
ici="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
depot="$(cd "$ici/../../.." && pwd)"
root="${1:-$(cd "$depot/.." && pwd)/work/wf/test-mc}"
rm -rf "$root"
mkdir -p "$root"
export FAKE_ROOT="$root/telephone"
S="$depot/research/tools/mc_rx_phone.sh"
FAKE="$ici/fake_adb_mc.sh"
EXTF="$FAKE_ROOT/sdcard/Android/data/com.vorqalux.app.debug/files/vq-multicam"
pass=0
fail=0
check() { # check NOM CODE_ATTENDU commande…
  local name="$1" want="$2"; shift 2
  local got
  "$@" > "$root/last.txt" 2>&1
  got=$?
  if [ "$got" = "$want" ]; then pass=$((pass + 1)); echo "OK    $name (code $got)"
  else fail=$((fail + 1)); echo "ÉCHEC $name : code $got, attendu $want"; tail -n 15 "$root/last.txt"; fi
}
has() { # has NOM MOTIF FICHIER
  if grep -qE -- "$2" "$3"; then pass=$((pass + 1)); echo "OK    $1"; else fail=$((fail + 1)); echo "ÉCHEC $1 : « $2 » absent de $3"; fi
}
yes_() { if eval "$2"; then pass=$((pass + 1)); echo "OK    $1"; else fail=$((fail + 1)); echo "ÉCHEC $1"; fi; }

apk="$root/app-debug.apk"
printf 'faux apk\n' > "$apk"
O="$root/sorties"

check "dry-run essai" 0 bash "$S" essai 0,1,2 --uc distincts --risque-redemarrage --secondes 30 --panne 'toutes@20;puits@25+5' --id d1 --dry-run --adb "$FAKE" --out "$O/dry"
has "dry-run : intention imprimée" "am start -S -W -n com.vorqalux.app.debug/com.vorqalux.receiver.multicam.MultiCamActivity --es vq_capteurs 0,1,2 --ei vq_secondes 30 --es vq_uc distincts --es vq_panne 'toutes@20;puits@25\+5' --ez vq_risque_redemarrage true --es vq_id d1" "$O/dry-dry-run/journal.txt"
has "dry-run : rien d'exécuté" "dry-run : rien n'a été exécuté" "$O/dry-dry-run/journal.txt"
yes_ "dry-run : faux téléphone intact" "[ ! -d '$FAKE_ROOT/sdcard/Android' ]"

check "usage : sous-commande inconnue" 64 bash "$S" lancer --adb "$FAKE" --out "$O/u"
check "usage : essai sans capteurs" 64 bash "$S" essai --adb "$FAKE" --out "$O/u"
check "usage : durée invalide" 64 bash "$S" essai 0 --secondes 0 --adb "$FAKE" --out "$O/u"
check "usage : valeur dangereuse refusée" 64 bash "$S" essai '0;reboot' --adb "$FAKE" --out "$O/u"
check "usage : « ; » refusé hors panne, même avec --id" 64 bash "$S" essai 0 --tailles '960x720;reboot' --id x1 --adb "$FAKE" --out "$O/u"
check "aucun appareil" 3 env FAKE_DEVICES=0 bash "$S" install --adb "$FAKE" --apk "$apk" --out "$O/d0"
check "deux appareils" 3 env FAKE_DEVICES=2 bash "$S" essai 0 --adb "$FAKE" --out "$O/d2"
check "APK absent" 3 bash "$S" install --adb "$FAKE" --apk "$root/absent.apk" --out "$O/a"

check "install" 0 bash "$S" install --adb "$FAKE" --apk "$apk" --out "$O/i"
has "install : libellé de l'appareil" "appareil : S24PLUS-A" "$O/i/journal.txt"
check "découverte" 0 bash "$S" decouverte --id d-1 --adb "$FAKE" --out "$O/d"
yes_ "découverte rapatriée" "[ -f '$O/d/d-1/decouverte.json' ]"
has "découverte : numéro masqué dans le fichier rapatrié" "SIMULATION \(faux adb\) sur S24PLUS-A" "$O/d/d-1/decouverte.json"
check "essai trio avec use cases (risque délibéré)" 0 bash "$S" essai 0,1,2 --uc distincts --risque-redemarrage --secondes 5 --id e-trio --adb "$FAKE" --out "$O/e"
has "essai : intention" "--es vq_capteurs 0,1,2 --ei vq_secondes 5 --es vq_uc distincts --ez vq_risque_redemarrage true --es vq_id e-trio" "$O/e/journal.txt"
has "essai : cadence par source" "source 2 : 29.90 i/s sur 4.0 s d'activité" "$O/e/e-trio/resume.txt"
has "essai : état et plan tenu" "état termine ; plan tenu True" "$O/e/e-trio/resume.txt"
has "essai : métadonnées tardives" "non disponibles à l'image 5 .*tardives vues 5" "$O/e/e-trio/resume.txt"
has "essai : décalage résumé" "décalage s0 − s1 \(métadonnées, synchronisation APPROXIMATE\) : moyenne \+123.0 µs" "$O/e/e-trio/resume.txt"
has "essai : décalage par images" "décalage s2 − s1 \(horodatages d.images\) : moyenne \+118.0 µs.* 320 / 320" "$O/e/e-trio/resume.txt"
has "essai : contrôle de session" "isSessionConfigurationSupported \(gén. 1\) : True" "$O/e/e-trio/resume.txt"
yes_ "essai : relevés avant et après" "[ -f '$O/e/e-trio/avant_thermique.txt' ] && [ -f '$O/e/e-trio/apres_battery.txt' ]"
check "essai avec panne injectée" 0 bash "$S" essai 0,1,2 --panne toutes@20 --secondes 40 --id e-panne --adb "$FAKE" --out "$O/e"
has "panne : redémarrage résumé" "redémarrage à 23.2 s : HAL_STALL_ALL.*silence avant décision 3250 ms, délai 2000 ms" "$O/e/e-panne/resume.txt"
has "panne : récupération" "récupération \[650\] ms" "$O/e/e-panne/resume.txt"
check "identifiant déjà pris" 64 bash "$S" essai 0 --id e-panne --adb "$FAKE" --out "$O/e"
check "rapport en échec" 4 env FAKE_ECHEC=1 bash "$S" essai natif --secondes 3 --id e-echec --adb "$FAKE" --out "$O/e"
check "essai dégradé (repli en route) : code 6" 6 env FAKE_DEGRADE=1 bash "$S" essai 0,1,2 --secondes 3 --id e-degrade --adb "$FAKE" --out "$O/e"
has "dégradé : signalé" "ESSAI DÉGRADÉ" "$O/e/e-degrade/resume.txt"

check "campagne courte" 0 bash "$S" campagne --secondes 2 --id k --adb "$FAKE" --apk "$apk" --out "$O/camp"
yes_ "campagne : 12 essais et la découverte" "[ \$(ls '$O/camp'/*/rapport.json | wc -l) = 13 ]"
has "campagne : tailles différentes" "vq_tailles 960x720,1920x1440,960x720" "$O/camp/journal.txt"
has "campagne : aperçu coupé" "--ez vq_apercu false" "$O/camp/journal.txt"
yes_ "essai interactif : aperçu actif par défaut" "! grep -q 'vq_apercu' '$O/e/journal.txt'"
check "essai : rotation d'aperçu" 0 bash "$S" essai 1 --rotation 180 --secondes 3 --id e-rot --adb "$FAKE" --out "$O/rot"
has "essai : rotation transmise" "--ei vq_rotation 180 --es vq_id e-rot" "$O/rot/journal.txt"
check "essai : rotation invalide refusée" 64 bash "$S" essai 1 --rotation 45 --id e-rot2 --adb "$FAKE" --out "$O/rot"
yes_ "campagne : ni mixte ni use cases imposés" "! grep -qE 'vq_formats prive|vq_uc ' '$O/camp/journal.txt'"
check "PRIVATE sans --risque-redemarrage : refusé" 64 bash "$S" essai 0,1,2 --formats prive,yuv,prive --id r1 --adb "$FAKE" --out "$O/r"
has "refus : l'incident est cité" "REFUS : --formats prive et --uc imposés ont fait redémarrer le téléphone le 2026-12-09" "$O/r/journal.txt"
check "use cases sans --risque-redemarrage : refusés" 64 bash "$S" essai 0,1,2 --uc 1,3,5 --id r2 --adb "$FAKE" --out "$O/r"
has "risque délibéré : avertissement" "ATTENTION : configuration à risque lancée délibérément" "$O/e/journal.txt"
has "campagne : natif 4000" "--es vq_capteurs natif --ei vq_secondes 2 --es vq_tailles 4000x3000" "$O/camp/journal.txt"
check "campagne avec pannes" 0 bash "$S" campagne --secondes 2 --avec-pannes --id kp --adb "$FAKE" --apk "$apk" --out "$O/camp2"
yes_ "campagne avec pannes : 16 essais et la découverte" "[ \$(ls '$O/camp2'/*/rapport.json | wc -l) = 17 ]"
has "campagne : source persistante" "--es vq_panne 'source2@20' --ez vq_panne_persistante true" "$O/camp2/journal.txt"

SHA=$(printf 'ab%.0s' $(seq 1 32))
check "décodage : trio, empreinte attendue conforme" 0 bash "$S" essai 0,1,2 --decodage --empreinte "$SHA" --fils 2,2 --egaliseur --secondes 30 --id d-trio --adb "$FAKE" --out "$O/d"
has "décodage : intention" "--es vq_capteurs 0,1,2 --ei vq_secondes 30 --ez vq_decodage true --es vq_empreinte_attendue $SHA --es vq_fils 2,2 --ez vq_egaliseur true --es vq_id d-trio" "$O/d/journal.txt"
has "décodage : bilan" "DÉCODAGE : PASS .*attendu $SHA : True ; arrêt : fichier reconstruit" "$O/d/d-trio/resume.txt"
has "décodage : contribution par source" "s2 : images 900 soumises .*symboles « premiers arrivés » 602 \\(doublons soi 3, autrui 7\\)" "$O/d/d-trio/resume.txt"
yes_ "décodage : trace native rapatriée" "[ -f '$O/d/d-trio/trace_natif.jsonl' ]"
check "décodage : paire sans s0 (source native 0 arrêtée)" 0 bash "$S" essai 1,2 --decodage --config '{"degrade":false}' --secondes 30 --id d-paire --adb "$FAKE" --out "$O/d"
has "décodage : config passée entre apostrophes" "--es vq_config '\\{\"degrade\":false\\}'" "$O/d/journal.txt"
has "décodage : source native 0 arrêtée" "source native 0 \\(créée d'office\\) arrêtée" "$O/d/d-paire/resume.txt"
check "décodage : fichier incomplet = mesure, code 0" 0 env FAKE_DECODE_STATUS=INCOMPLETE bash "$S" essai 1 --decodage --secondes 30 --id d-inc --adb "$FAKE" --out "$O/d"
check "décodage : options sans --decodage refusées" 64 bash "$S" essai 0 --egaliseur --id d-x --adb "$FAKE" --out "$O/u"
check "décodage : empreinte invalide refusée" 64 bash "$S" essai 0 --decodage --empreinte 12 --id d-y --adb "$FAKE" --out "$O/u"
check "décodage : apostrophe refusée dans --config" 64 bash "$S" essai 0 --decodage --config "{'a':1}" --id d-z --adb "$FAKE" --out "$O/u"
check "campagne de décodage" 0 bash "$S" campagne-decodage --secondes 5 --empreinte "$SHA" --adb "$FAKE" --apk "$apk" --out "$O/cd" --id kd
yes_ "campagne de décodage : 11 essais (natif début et fin, 7 sélections, natif fils élargis, natif 4K)" "[ \$(ls '$O/cd'/*/rapport.json | wc -l) = 11 ]"
has "campagne de décodage : natif avec autant de fils que le trio" "--es vq_capteurs natif --ei vq_secondes 5 --es vq_tailles 1920x1080 --ez vq_apercu false --ez vq_decodage true --es vq_empreinte_attendue $SHA --es vq_fils 7,7 --ei vq_budget_fils 16" "$O/cd/journal.txt"
has "campagne de décodage : natif 3840 × 2160" "--es vq_capteurs natif --ei vq_secondes 5 --es vq_tailles 3840x2160" "$O/cd/journal.txt"
has "campagne de décodage : attente thermique tracée" "thermique 0 ≤ 1 après 0 s d'attente" "$O/cd/journal.txt"
yes_ "campagne de décodage : natif au début et à la fin" "[ -f '$O/cd/kd-dec-natif-debut/rapport.json' ] && [ -f '$O/cd/kd-dec-natif-fin/rapport.json' ]"
yes_ "campagne de décodage : ordre direct (s0 avant trio)" "[ \$(grep -n 'essai kd-dec-s0 :' '$O/cd/journal.txt' | head -1 | cut -d: -f1) -lt \$(grep -n 'essai kd-dec-trio :' '$O/cd/journal.txt' | head -1 | cut -d: -f1) ]"
check "campagne de décodage sans empreinte : refusée" 64 bash "$S" campagne-decodage --secondes 5 --adb "$FAKE" --apk "$apk" --out "$O/cd0" --id k0
check "campagne de décodage --sans-empreinte, ordre inversé, chaleur persistante" 0 env FAKE_THERMAL=3 MC_THERMAL_POLL=0 bash "$S" campagne-decodage --sans-empreinte --ordre-inverse --attente-max 0 --secondes 5 --adb "$FAKE" --apk "$apk" --out "$O/cd2" --id k2
has "sans empreinte : avertissement visible" "ATTENTION : campagne SANS empreinte attendue" "$O/cd2/journal.txt"
has "sans empreinte : colonne non vérifié" "k2-dec-trio .* \\| non vérifié$" "$O/cd2/bilan_campagne.txt"
has "chaleur persistante : dépassement tracé" "k2-dec-s0 .*\\| [0-9]+ DÉPASSÉE \\|" "$O/cd2/bilan_campagne.txt"
yes_ "ordre inversé (trio avant s0)" "[ \$(grep -n 'essai k2-dec-trio :' '$O/cd2/journal.txt' | head -1 | cut -d: -f1) -lt \$(grep -n 'essai k2-dec-s0 :' '$O/cd2/journal.txt' | head -1 | cut -d: -f1) ]"
check "campagne de décodage dégradée : code 6" 6 env FAKE_DEGRADE=1 bash "$S" campagne-decodage --secondes 5 --empreinte "$SHA" --adb "$FAKE" --apk "$apk" --out "$O/cd3" --id k3
has "campagne de décodage : même durée et mêmes tailles" "--es vq_capteurs 1,2 --ei vq_secondes 5 --es vq_tailles 1920x1080 --ez vq_apercu false --ez vq_decodage true" "$O/cd/journal.txt"
has "campagne de décodage : tableau comparatif" "kd-dec-s1s2 \\| 1920x1080 \\| 2,2 \\| termine \\| PASS \\| 41.5 \\| 1300 \\|.*\\| True$" "$O/cd/bilan_campagne.txt"

# Protocole de visée, libellé, horodatage, aperçu de la source de visée, top trié par CPU.
check "visée : options passées" 0 env FAKE_DELAI_RAPPORT=6 bash "$S" essai 1 --decodage --visee-s 3 --visee-max 5 --visee-source 1 --sans-bip --horodatage image --libelle s1-r1 --apercu-visee --secondes 2 --id v-1 --adb "$FAKE" --out "$O/v"
has "visée : intention" "--es vq_apercu visee --es vq_libelle s1-r1 --ez vq_decodage true --ei vq_visee_s 3 --ei vq_visee_max_s 5 --ei vq_visee_source 1 --ez vq_bip false --es vq_horodatage image --es vq_id v-1" "$O/v/journal.txt"
has "visée : bilan au temps visé, attente et pertes à part" "VISÉE : visee sur s1 \\(2.0 s de bandeau exigées, au plus 60 s\\) ; attente de visée 4.5 s ; temps visé 21.0 s ; pertes de visée 0.0 s" "$O/v/v-1/resume.txt"
has "top : dernière itération retriée par CPU" "top \\(dernière itération, par %CPU\\) : 4321 302.0 com.vorqalux.app.debug \\| 812 140.0 vendor" "$O/v/v-1/resume.txt"
has "top : HAL caméra présent" "top \\(HAL caméra\\) : 812 140.0 vendor.hardware.camera.provider-service_64" "$O/v/v-1/resume.txt"
yes_ "top : commande triée par CPU, liste entière" "grep -q 'PID' '$O/v/v-1/top_mi_parcours.txt' && grep -q -- '-s 2 -o PID' '$S' && ! grep -q -- '-m 20' '$S'"
check "visée : jamais visé = échec motivé (code 4)" 4 env FAKE_VISEE=jamais bash "$S" essai 0,1,2 --decodage --secondes 5 --id v-jamais --adb "$FAKE" --out "$O/v"
has "visée : motif jamais visé" "jamais visé : aucune visée stable" "$O/v/v-jamais/resume.txt"
check "visée : options sans --decodage refusées" 64 bash "$S" essai 1 --visee-s 2 --id v-x --adb "$FAKE" --out "$O/u"
check "visée : horodatage invalide refusé" 64 bash "$S" essai 1 --decodage --horodatage autre --id v-y --adb "$FAKE" --out "$O/u"
check "libellé invalide refusé" 64 bash "$S" essai 1 --libelle 'deux mots' --id v-z --adb "$FAKE" --out "$O/u"

# Comparaison : ordre alterné, répétitions, annonce, pause, tableau par configuration.
check "comparaison" 0 bash "$S" comparaison --empreinte "$SHA" --configs s1,s0s1,trio --repetitions 2 --pause-entre 0 --secondes 5 --adb "$FAKE" --apk "$apk" --out "$O/cmp" --id kc
yes_ "comparaison : 6 essais" "[ \$(ls '$O/cmp'/*/rapport.json | wc -l) = 6 ]"
has "comparaison : ordre alterné annoncé" "ordre alterné : s1 s0s1 trio trio s0s1 s1" "$O/cmp/journal.txt"
yes_ "comparaison : essais lancés dans l'ordre alterné" "[ \"\$(grep -oE 'essai kc-[a-z0-9]+-r[0-9] :' '$O/cmp/journal.txt' | tr '\\n' ' ')\" = 'essai kc-s1-r1 : essai kc-s0s1-r1 : essai kc-trio-r1 : essai kc-trio-r2 : essai kc-s0s1-r2 : essai kc-s1-r2 : ' ]"
has "comparaison : annonce de chaque essai" "== ESSAI 4/6 : TRIO \\(répétition 2/2\\) : REPLACEZ-VOUS" "$O/cmp/journal.txt"
has "comparaison : nom affiché, aperçu de la source de visée, essai de comparaison" "--es vq_tailles 1920x1080 --es vq_apercu visee --es vq_libelle trio-r2 --ez vq_decodage true --es vq_empreinte_attendue $SHA --ez vq_comparaison true --es vq_id kc-trio-r2" "$O/cmp/journal.txt"
has "comparaison : réussis, fichier, premier bloc, octets à durée fixe" "^trio \\| 2 \\| 2 \\| 0 \\| 0 \\| 0 \\| 18.0 \\[18.0 – 18.0\\] \\(2\\) \\| 16.5 \\[16.5 – 16.5\\] \\(2\\) \\| 524288.0 \\[524288.0 – 524288.0\\] \\(2\\)" "$O/cmp/bilan_comparaison.txt"
has "comparaison : rappel une séance, ordre équilibré" "RAPPEL : UNE séance, téléphone tenu À LA MAIN.*ordre équilibré \\(A B C C B A\\)" "$O/cmp/bilan_comparaison.txt"
has "comparaison : fichier avant la visée impossible, dit" "Fichier reconstruit avant la visée stable : impossible" "$O/cmp/bilan_comparaison.txt"
check "comparaison : nombre impair de répétitions refusé" 64 bash "$S" comparaison --empreinte "$SHA" --configs s1 --repetitions 3 --adb "$FAKE" --apk "$apk" --out "$O/cmp2"
check "comparaison : --brut refusé" 64 bash "$S" comparaison --empreinte "$SHA" --configs s1 --brut --adb "$FAKE" --apk "$apk" --out "$O/cmp3"
check "comparaison dégradée : code 6" 6 env FAKE_DEGRADE=1 bash "$S" comparaison --empreinte "$SHA" --configs s1,trio --repetitions 2 --pause-entre 0 --secondes 5 --adb "$FAKE" --apk "$apk" --out "$O/cmp4" --id kg
has "comparaison dégradée : listée à part, hors moyennes" "^trio \\| 2 \\| 0 \\| 0 \\| 2 \\| 0 \\| - \\| - \\| - " "$O/cmp4/bilan_comparaison.txt"
has "comparaison dégradée : essais nommés" "dégradé, hors moyennes : kg-trio-r1" "$O/cmp4/bilan_comparaison.txt"
check "comparaison : configuration inconnue refusée" 64 bash "$S" comparaison --empreinte "$SHA" --configs s1,quatuor --adb "$FAKE" --apk "$apk" --out "$O/cmp0"
check "comparaison sans empreinte refusée" 64 bash "$S" comparaison --configs s1 --adb "$FAKE" --apk "$apk" --out "$O/cmp1"

# Enregistrement brut : demandé, rapatrié, vérifié, effacé.
check "brut : essai avec enregistrement" 0 bash "$S" essai 1 --brut --brut-secondes 10 --brut-source 1 --secondes 2 --id b-1 --adb "$FAKE" --out "$O/b"
has "brut : intention" "--ez vq_brut true --ei vq_brut_s 10 --ei vq_brut_source 1" "$O/b/journal.txt"
has "brut : résumé" "ENREGISTREMENT BRUT : s1 4x2, 3 images écrites, 0 abandonnées" "$O/b/b-1/resume.txt"
yes_ "brut : pas rapatrié par l'essai lui-même" "[ ! -e '$O/b/b-1/brut' ]"
check "brut : rapatrier puis effacer" 0 bash "$S" brut b-1 --adb "$FAKE" --out "$O/b2"
yes_ "brut : jeu complet rapatrié" "[ \$(wc -c < '$O/b2/b-1/brut/luma.raw') = 24 ] && [ -f '$O/b2/b-1/brut/meta.json' ] && [ \$(wc -l < '$O/b2/b-1/brut/frames.jsonl') = 3 ]"
yes_ "brut : effacé du faux téléphone" "[ ! -e '$EXTF/b-1/brut' ] && [ -f '$EXTF/b-1/rapport.json' ]"
check "brut : rien à rapatrier = échec, rien d'effacé" 1 bash "$S" brut b-1 --adb "$FAKE" --out "$O/b3"
check "brut : options sans --brut refusées" 64 bash "$S" essai 1 --brut-secondes 5 --id b-x --adb "$FAKE" --out "$O/u"

check "pull d'une sortie" 0 bash "$S" pull e-trio --adb "$FAKE" --out "$O/pull1"
check "pull de tout (dont un rapport en échec)" 4 bash "$S" pull --adb "$FAKE" --out "$O/pull"
yes_ "pull : sorties rapatriées" "[ -f '$O/pull/k-trio/rapport.json' ]"
check "clean" 0 bash "$S" clean --adb "$FAKE" --out "$O/c"
yes_ "faux téléphone nettoyé" "[ ! -e '$EXTF' ]"

if grep -rqF FAKE0SERIAL0123 "$O"; then fail=$((fail + 1)); echo "ÉCHEC numéro de série retrouvé :"; grep -rlF FAKE0SERIAL0123 "$O" | head
else pass=$((pass + 1)); echo "OK    numéro de série absent de toutes les sorties"; fi
echo "RÉSULTAT : $pass réussis, $fail en échec"
[ "$fail" = 0 ]
