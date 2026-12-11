#!/usr/bin/env bash
# FAUX adb de l'essai à blanc de la séance I (aucun téléphone) : délègue au faux adb multicapteur du dépôt
# (apps/android/tools/fake_adb_mc.sh, qui simule l'activité), puis, pour chaque essai avec décodage, réécrit
# la sortie simulée comme le ferait la bibliothèque ABI 2.3 : trace native (ligne start avec
# config.ruler_purity = valeur de vq_config, sinon 0.95 ; ligne finish avec blocs par type, compteurs) et
# rapport (config_native, visée, bilan). Valeurs FICTIVES. Scénario : FAKE_I_SCENARIO, un jeton par essai
# dans l'ordre des lancements (compteur dans FAKE_ROOT) : PASS:<s> | INCOMPLETE | JAMAIS | FAUX | CRC:<s> |
# SANSPURETE:<s> (bibliothèque ancienne : pas de ruler_purity dans config) ; défaut PASS:40.
set -uo pipefail
ICI=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
FAUX=$ICI/../../../apps/android/tools/fake_adb_mc.sh
: "${FAKE_ROOT:?FAKE_ROOT exigé}"
if [ "${1:-}" = shell ] && [[ "${*:2}" == "am start"*"vq_decodage true"* ]]; then
  bash "$FAUX" "$@"
  rc=$?
  n=$(( $(cat "$FAKE_ROOT/compteur_I" 2> /dev/null || echo 0) + 1 ))
  echo "$n" > "$FAKE_ROOT/compteur_I"
  jeton=$(cut -d, -f"$n" <<<"${FAKE_I_SCENARIO:-}")
  PYTHONIOENCODING=utf-8 python -I -B -X utf8 - "$FAKE_ROOT" "${*:2}" "${jeton:-PASS:40}" <<'EOF'
import json, os, re, sys
root, ligne, jeton = sys.argv[1:4]
rid = re.search(r"--es vq_id (\S+)", ligne).group(1)
m = re.search(r"--es vq_config '([^']*)'", ligne)
cfg = json.loads(m.group(1)) if m else {}
sha = re.search(r"--es vq_empreinte_attendue (\S+)", ligne).group(1)
secs = int(re.search(r"--ei vq_secondes (\d+)", ligne).group(1))
d = os.path.join(root, "sdcard/Android/data/com.vorqalux.receiver/files/vq-multicam", rid)
r = json.load(open(os.path.join(d, "rapport.json"), encoding="utf-8"))
quoi, _, t = jeton.partition(":")
t = float(t) if t else None
pur = cfg.get("ruler_purity", 0.95)
base = {"front_threads": 2, "ldpc_threads": 2, "degrade": True, "neighbor_eq": False, "accept": "first", "expect_sha256": sha}
conf = dict(base) if quoi == "SANSPURETE" else dict(base, ruler_purity=float(pur))
ok_fichier = quoi in ("PASS", "CRC", "SANSPURETE")
types = [{"type": "c8:0", "states": 300, "blocks_shown": 900, "blocks_decoded": 900 if ok_fichier else 420},
         {"type": "c2:3", "states": 0, "blocks_shown": 0, "blocks_decoded": 0}]
fin = {"event": "finish", "blocks": {"shown": 900, "decoded": types[0]["blocks_decoded"], "lost_crc": 2 if quoi == "CRC" else 0,
                                     "lost_not_converged": 900 - types[0]["blocks_decoded"]},
       "states": {"decoded": 300, "abandoned_before_calibration": 0, "abandoned_before_ldpc": 1},
       "pipeline": {"counters": {"type_skipped": 640, "states_lost": 3}}, "sources": [{"source": 0, "types": types}]}
with open(os.path.join(d, "trace_natif.jsonl"), "w", encoding="utf-8") as f:
    f.write(json.dumps({"event": "start", "abi": 2, "config": conf}) + "\n")
    if quoi != "JAMAIS":
        f.write(json.dumps(fin) + "\n")
dc = r["decodage"]
dc["config_native"] = dict(base, **cfg)
b = dc["bilan"]
if quoi == "JAMAIS":
    r.update(ok=False, etat="echec", arret="jamais visé", erreurs=["jamais visé : simulé"])
    r["visee"] = {"etat": "jamais_visee", "attente_visee_s": 60.0, "pertes_visee_s": 0.0, "temps_jusqu_au_fichier_s": None}
    b.update(statut="NOTHING_RECEIVED", sha256_relu=None, conforme_attendu=None)
else:
    fin_s = (t if ok_fichier else float(secs)) + 0.5
    r["visee"] = {"etat": "visee", "attente_visee_s": 3.0, "origine_s": 5.0, "fin_capture_s": 5.0 + fin_s, "pertes_visee_s": 1.0,
                  "temps_jusqu_au_fichier_s": t if ok_fichier else None}
    if ok_fichier:
        b.update(statut="PASS", sha256_relu=sha, conforme_attendu=True)
    elif quoi == "FAUX":
        b.update(statut="FAIL", sha256_relu="00" * 32, conforme_attendu=False)
        r.update(ok=False, etat="echec", erreurs=["décodage : FAIL (simulé)"])
    else:
        b.update(statut="INCOMPLETE", sha256_relu=None, conforme_attendu=None)
r["mesures"] = {"thermique_debut": 0, "thermique_fin": 1, "batterie_temperature_dc_debut": 300, "batterie_temperature_dc_fin": 312}
r["nature"] = "SIMULATION (faux adb de la séance I)"
json.dump(r, open(os.path.join(d, "rapport.json"), "w", encoding="utf-8"), ensure_ascii=False)
EOF
  exit "$rc"
fi
exec bash "$FAUX" "$@"
