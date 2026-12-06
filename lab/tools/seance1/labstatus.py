#!/usr/bin/env python3
"""Lit status.json de VORQALUX Lab Capture sur l'entrée standard et résume l'état d'une commande.

Usage : adb … cat files/status.json | python -I -X utf8 labstatus.py <req_id>
        adb … cat files/status.json | python -I -X utf8 labstatus.py --cmd <req_id>
        adb … cat files/status.json | python -I -X utf8 labstatus.py --disk
        adb … cat files/status.json | python -I -X utf8 labstatus.py --burst

Sortie de « <req_id> » (rafale, une ligne) :
  REFUSED <message>        la commande <req_id> a été refusée (last_command.accepted = false)
  DONE_OK <résumé>         la rafale <req_id> est terminée sans erreur (last_result.ok = true)
  DONE_FAIL <erreur>       la rafale <req_id> est terminée en erreur
  WAIT <état> <progrès> … seq=<n> vu=<0|1>
                           rafale en cours ou pas encore commencée ; seq = compteur de publication de
                           status.json (figé : application gelée, téléphone verrouillé) ; vu = 1 si la
                           commande <req_id> a été reçue (last_command ou burst)
  NOSTATUS                 status.json illisible (application absente, pas encore écrit…)
Sortie de « --cmd <req_id> » (effet d'une commande quelconque : CONFIG, DELETE, PREVIEW, STATUS…) :
  ACCEPTED <message> | REFUSED <message> | PENDING seq=<n> | NOSTATUS
Sortie de « --disk » : « <plafond> <occupé> <libre interne> <seq> » en octets (« - » si absent).
Sortie de « --burst » : nom du jeu en cours d'enregistrement (burst.set), « - » s'il n'y en a pas.
Banc de mesure seulement : rien n'est renvoyé à l'émetteur.
"""
import json
import sys


def main():
    args = sys.argv[1:]
    raw = sys.stdin.read().strip()
    try:
        st = json.loads(raw)
    except ValueError:
        print("NOSTATUS")
        return
    if not isinstance(st, dict):
        print("NOSTATUS")
        return
    cmd = st.get("last_command") or {}
    if args and args[0] == "--disk":
        d = st.get("disk") or {}

        def v(k):
            x = d.get(k)
            return str(int(x)) if isinstance(x, (int, float)) else "-"
        print(f"{v('cap_bytes')} {v('used_bytes')} {v('free_internal_bytes')} {st.get('seq', '-')}")
        return
    if args and args[0] == "--burst":
        b = st.get("burst") or {}
        print(b.get("set") or "-")
        return
    if args and args[0] == "--cmd":
        rid = args[1]
        if cmd.get("req_id") == rid:
            print(("ACCEPTED " if cmd.get("accepted") else "REFUSED ") + str(cmd.get("message")))
        else:
            print(f"PENDING seq={st.get('seq')}")
        return
    rid = args[0]
    res = st.get("last_result") or {}
    if res.get("req_id") == rid:
        if res.get("ok"):
            keys = ("frames_written", "dropped_total", "pool_drops", "recorded_fps", "sensor_fps",
                    "settings_confirmed", "finish_reason")
            print("DONE_OK " + " ".join(f"{k}={res.get(k)}" for k in keys))
        else:
            print(f"DONE_FAIL {res.get('error')}")
        return
    if cmd.get("req_id") == rid and cmd.get("accepted") is False:
        print(f"REFUSED {cmd.get('message')}")
        return
    b = st.get("burst") or {}
    prog = ""
    if b.get("req_id") == rid:
        prog = (f"écrites={b.get('written')}/{b.get('frames_target')} perdues={b.get('dropped_total')} "
                f"pool_drops={b.get('pool_drops')} verrou_en_attente={b.get('lock_pending')}")
    seen = 1 if (cmd.get("req_id") == rid or b.get("req_id") == rid) else 0
    th = st.get("thermal") or {}
    print(f"WAIT {st.get('state')} {prog} thermique={th.get('thermal_status_name')} "
          f"batterie={th.get('battery_temp_c')}°C seq={st.get('seq')} vu={seen}".replace("  ", " "))


if __name__ == "__main__":
    main()
