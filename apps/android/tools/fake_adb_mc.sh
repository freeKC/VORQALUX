#!/usr/bin/env bash
# FAUX adb pour éprouver tools/mc_rx_phone.sh SANS téléphone (aucun appareil, aucun réseau).
# Un « téléphone » = le dossier FAKE_ROOT ; les commandes `shell` s'exécutent LOCALEMENT après
# réécriture des chemins. L'activité .multicam.MultiCamActivity est simulée : elle écrit tout de
# suite decouverte.json, trace.jsonl, rapport.json et etat.json (format de l'application, valeurs
# FICTIVES).
#
# Variables : FAKE_ROOT (obligatoire) ; FAKE_DEVICES (1 par défaut ; 0 ou 2 pour éprouver les
# refus) ; FAKE_ECHEC=1 (rapport en échec, « ok »: false) ; FAKE_DEGRADE=1 (repli en route : état
# « degrade », plan non tenu) ; FAKE_DECODE_STATUS (PASS par défaut ; INCOMPLETE…) pour les essais
# avec vq_decodage ; FAKE_THERMAL (0 par défaut) : statut rendu par dumpsys thermalservice.
#
# Le faux appareil a un numéro de série de test (FAKE0SERIAL0123) que le script doit masquer
# partout : `devices`, `am start`, `logcat`, messages d'erreur ET fichiers rapatriés (la
# découverte simulée le contient).
set -uo pipefail
unset MSYS_NO_PATHCONV
: "${FAKE_ROOT:?FAKE_ROOT exigé}"
SERIAL=FAKE0SERIAL0123
PKG=com.vorqalux.receiver
devices="${FAKE_DEVICES:-1}"
EXT="$FAKE_ROOT/sdcard/Android/data/$PKG/files/vq-multicam"
mkdir -p "$FAKE_ROOT/data/local/tmp" "$FAKE_ROOT/sdcard"
map() {
  local s="$1"
  s="${s//\/data\/local\/tmp/$FAKE_ROOT/data/local/tmp}"
  s="${s//\/sdcard/$FAKE_ROOT/sdcard}"
  printf '%s' "$s"
}
extra() { # valeur d'un extra d'am start : extra NOM « ligne »
  printf '%s\n' "$2" | sed -nE "s/.*--(es|ei|ef|ez) $1 ('[^']*'|[^ ]+).*/\2/p" | tr -d "'"
}

essai() {
  local line="$1"
  echo "Starting: Intent { cmp=$PKG/.multicam.MultiCamActivity } on $SERIAL"
  local id caps secs uc panne tailles formats dec
  id=$(extra vq_id "$line"); caps=$(extra vq_capteurs "$line"); secs=$(extra vq_secondes "$line")
  uc=$(extra vq_uc "$line"); panne=$(extra vq_panne "$line"); tailles=$(extra vq_tailles "$line")
  formats=$(extra vq_formats "$line"); dec=$(extra vq_decouverte "$line")
  local decodage sha
  decodage=$(extra vq_decodage "$line"); sha=$(extra vq_empreinte_attendue "$line")
  local fils; fils=$(extra vq_fils "$line")
  local o="$EXT/$id"
  mkdir -p "$o"
  PYTHONIOENCODING=utf-8 python -I -X utf8 - "$o" "$id" "${caps:-tous}" "${secs:-60}" "${uc:-aucun}" "${panne:-}" "${tailles:-960x720}" "${formats:-yuv}" "${dec:-false}" "${FAKE_ECHEC:-0}" "$SERIAL" "${FAKE_DEGRADE:-0}" "${decodage:-false}" "${sha:-}" "${FAKE_DECODE_STATUS:-PASS}" "${fils:-}" <<'EOF'
import json, os, sys
o, rid, caps, secs, uc, panne, tailles, formats, dec, echec, serial, degrade, decodage, sha, dstatus, fils = sys.argv[1:17]
secs = int(secs)
disc = {"format": "vq-mc-decouverte-1", "ids_publics": ["0", "1"], "groupes_logiques": [{"camera_logique": "0", "ids_physiques": ["a", "b", "c"]}],
        "notes": [f"SIMULATION (faux adb) sur {serial}"]}
open(os.path.join(o, "decouverte.json"), "w", encoding="utf-8").write(json.dumps(disc) + "\n")
srcs = [0] if caps == "natif" else ([0, 1, 2] if caps in ("tous", "auto") else [int(x) for x in caps.replace("+", ",").split(",")])
etat = "echec" if echec == "1" else ("degrade" if degrade == "1" else "termine")
r = {"format": "vq-mc-rapport-1", "run_id": rid, "ok": etat == "termine", "etat": etat, "plan_tenu": None if dec == "true" else etat == "termine",
     "erreurs": ["simulé"] if echec == "1" else (["plan non tenu : simulé"] if degrade == "1" else []),
     "nature": "SIMULATION (faux adb)", "parametres": {"vq_capteurs": caps, "vq_tailles": tailles, "vq_formats": formats, "vq_uc": uc, "vq_secondes": secs, "vq_panne": [panne] if panne else [], "vq_fils": fils or None},
     "decouverte": {"groupes": ["0:a/b/c"], "groupe_par_defaut": "0", "synchronisation": "APPROXIMATE", "stream_use_cases": [0, 1, 2, 3, 4, 5], "concurrentes": ["0,1"]}}
if dec != "true":
    stalled = "toutes" in panne
    r["plan"] = {"flux": [{"source": s, "id_physique": "abc"[s] if caps != "natif" else None, "focale_mm": [2.2, 5.4, 7.0][s], "taille": tailles.split(",")[0], "format": "yuv", "use_case_nom": "PREVIEW" if uc == "distincts" else "non imposé"} for s in srcs], "notes": []}
    r["cumuls"] = {"redemarrages": 1 if stalled else 0, "replis": 1 if degrade == "1" else 0, "type_synchronisation": "APPROXIMATE",
                   "sources": [{"source": s, "fps_moyen": 29.9, "temps_actif_s": float(secs - 1), "meta_tardives": secs, "ts_egal_logique": 0, "resultat_physique_absent": 0, "recues": 30 * secs, "livrees": 30 * secs, "abandonnees_puits": 0, "masquees_injection": 90 if stalled else 0, "meta_exactes": 29 * secs, "meta_non_dispo_image": secs, "tampons_perdus": 0} for s in srcs]}
    r["redemarrages"] = [{"s": 23.2, "incident": "HAL_STALL_ALL", "motif": "simulé", "sources": srcs, "abandonnee": None, "delai_ms": 2000, "silence_avant_decision_ms": 3250}] if stalled else []
    r["configuration_ms"] = [900, 850] if stalled else [900]
    r["premiere_image_ms"] = [1000]
    r["recuperation_ms"] = [650] if stalled else []
    r["fermeture_ms"] = [40]
    r["controles_session"] = [{"gen": 1, "isSessionConfigurationSupported": True}]
    r["mesures"] = {"thermique_debut": 0, "thermique_fin": 1, "marge_thermique_10s_debut": 0.3, "marge_thermique_10s_fin": 0.5, "cpu_processus_coeurs_moyens": 0.3}
    ref = 1 if 1 in srcs else srcs[0]
    with open(os.path.join(o, "trace.jsonl"), "w", encoding="utf-8") as t:
        t.write(json.dumps({"t": "debut", "format": "vq-mc-trace-1", "run_id": rid}) + "\n")
        for k in range(1, min(secs, 5) + 1):
            sync = [{"ref": ref, "source": s, "n": 30, "decalage_moy_us": 120.0 + k if s != ref else None} for s in srcs if s != ref]
            simg = [{"ref": ref, "source": s, "images_ref": 64, "appariees": 64, "decalage_moy_us": 118.0} for s in srcs if s != ref]
            t.write(json.dumps({"t": "stats", "s": float(k), "sync": sync, "sync_images": simg}) + "\n")
if decodage == "true" and dec != "true":
    reread = ("ab" * 32) if dstatus == "PASS" else None
    srcs_d = r["plan"]["flux"]
    r["arret"] = "fichier reconstruit" if dstatus == "PASS" else "durée atteinte"
    r["decodage"] = {"nature": "SIMULATION (faux adb)", "source_native_0_arretee": 0 not in [f["source"] for f in srcs_d],
        "bilan": {"statut": dstatus, "motif": "simulé", "fichier": "f.bin" if reread else None, "taille": 524288 if reread else None,
                  "sha256_relu": reread, "sha256_attendu": sha or None, "conforme_attendu": (reread == sha) if (sha and reread) else None},
        "final": {"global": {"etats_distincts": 900, "etats_communs": 40, "etats_uniques": 860, "contradictions": 0, "octets_prouves": 524288 if reread else 1000,
                             "temps_utile_reconstruction_s": 41.5 if reread else None, "ouverture_premiere_image_ms": 1300, "debit_utile_moyen_o_s": 3400.5, "recouvrement_etats": [[500, 40], [40, 440]], "ordre_matrices": [1, 0]},
                  "sources": [{"source": f["source"], "images_soumises": 30 * secs, "images_acceptees": 30 * secs, "etats_vus": 450, "etats_exclusifs": 430, "etats_partages": 20,
                               "blocs_valides": 400, "symboles_premiers_arrives": 600 + f["source"], "doublons_soi": 3, "doublons_autrui": 7, "codes_soumission": {"ACCEPTED": 30 * secs}} for f in srcs_d]}}
    open(os.path.join(o, "trace_natif.jsonl"), "w", encoding="utf-8").write(json.dumps({"event": "start"}) + "\n")
tmp = os.path.join(o, "rapport.json.tmp")
open(tmp, "w", encoding="utf-8").write(json.dumps(r, ensure_ascii=False) + "\n")
os.replace(tmp, os.path.join(o, "rapport.json"))
open(os.path.join(o, "etat.json"), "w", encoding="utf-8").write(json.dumps({"run_id": rid, "etat": "termine"}) + "\n")
EOF
  echo "Status: ok"
}

case "${1:-}" in
  version) echo "Android Debug Bridge version 0.0.0 (FAUX adb de test)" ;;
  devices)
    echo "List of devices attached"
    for i in $(seq 1 "$devices"); do printf '%s%s\tdevice\n' "$SERIAL" "$([ "$i" = 1 ] || echo "$i")"; done
    echo ;;
  install)
    apk="${*: -1}"
    [ -f "$apk" ] || { echo "adb: failed to stat $apk on $SERIAL" >&2; exit 1; }
    echo "Performing Streamed Install"; echo "Success" ;;
  shell)
    shift
    c="$*"
    case "$c" in
      "getprop ro.product.cpu.abi") echo "${FAKE_ABI:-arm64-v8a}"; exit 0 ;;
      "am start"*) essai "$c"; exit 0 ;;
      "am force-stop"*) exit 0 ;;
      "dumpsys battery") printf 'Current Battery Service state:\n  USB powered: true\n  level: 80\n  temperature: 310\n'; exit 0 ;;
      "dumpsys thermalservice") printf 'IsStatusOverride: false\nThermal Status: %s\n' "${FAKE_THERMAL:-0}"; exit 0 ;;
      top*) printf '  PID USER  %%CPU ARGS\n 812 cameraserver 140.0 vendor.hardware.camera.provider-service_64\n'; exit 0 ;;
      date*) echo "12-09 11:00:00.000"; exit 0 ;;
      logcat*) echo "12-09 11:00:01.000 I/VQ-MC( 1234): VQMC DONE run=x ok=true ($SERIAL)"; exit 0 ;;
    esac
    bash -c "$(map "$c")"
    ;;
  pull)
    src=$(map "$2"); dst="$3"
    [ -e "$src" ] || { echo "adb: error: remote object '$2' does not exist ($SERIAL)" >&2; exit 1; }
    cp -r "$src" "$dst" && echo "$2: 1 file pulled (FAUX adb)" ;;
  *) echo "faux adb : commande non simulée : $*" >&2; exit 1 ;;
esac
