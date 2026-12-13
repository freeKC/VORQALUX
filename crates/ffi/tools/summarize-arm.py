"""Résumé des sorties brutes de crates/ffi/tools/arm-measure.sh (tableaux Markdown).

Usage : python crates/ffi/tools/summarize-arm.py <dossier out>
Ne calcule rien qui ne soit pas dans les fichiers : médianes et extrêmes viennent des
programmes mesurés eux-mêmes.
"""

import json
import pathlib
import re
import sys


def first_json(text):
    i = text.index("{")
    j = text.rindex("}")
    return json.loads(text[i : j + 1])


def main(out):
    out = pathlib.Path(out)
    print("## Appareil\n")
    print("```\n" + (out / "device.txt").read_text(encoding="utf-8", errors="replace").strip() + "\n```\n")
    after = out / "device_after.txt"
    if after.exists():
        print("Après la campagne :\n\n```\n" + after.read_text(encoding="utf-8", errors="replace").strip() + "\n```\n")
    print("## Artefacts\n\n```\n" + (out / "artifacts.txt").read_text(encoding="utf-8").strip() + "\n```\n")

    print("## vorqalux-lab bench\n")
    print("| Mesure | run | itérations | médiane (µs) | min (µs) | max (µs) | débit | note |")
    print("|---|---|---:|---:|---:|---:|---|---|")
    for k in (1, 2):
        p = out / f"bench{k}.json"
        if not p.exists():
            continue
        d = first_json(p.read_text(encoding="utf-8"))
        for m in d["measures"]:
            thr = "" if m["throughput"] is None else f"{m['throughput']:.1f} {m['throughput_unit']}"
            print(
                f"| {m['name']} | {k} | {m['iterations']} | {m['median_us']:.1f} | {m['min_us']:.1f} | "
                f"{m['max_us']:.1f} | {thr} | {m['note'] or ''} |"
            )
    print()

    print("## vorqalux-lab decode-frames\n")
    print("| Images | Captures | Verrouillées | Démodulation totale (s) | ms/image | CRC B/H/V/D | Statut | SHA-256 relu sur l'appareil |")
    print("|---|---:|---:|---:|---:|---|---|---|")
    for r in ("f1080", "f4k"):
        p = out / f"decode_{r}.txt"
        if not p.exists():
            continue
        t = p.read_text(encoding="utf-8", errors="replace")
        j = first_json(t)
        o = j["optical"]
        sha = re.findall(r"^([0-9a-f]{64})\s", t, re.M)
        print(
            f"| {r} | {o['captures']} | {o['locked']} | {o['demod_seconds']:.3f} | "
            f"{o['demod_seconds'] / o['captures'] * 1000:.3f} | {'/'.join(str(l['crc_ok']) for l in o['lanes'])} | "
            f"{j['status']} (sha_match={j['sha_match']}) | {sha[0] if sha else 'absent'} |"
        )
    print()

    print("## vq_ffi_bench (NativeSession::process_frame)\n")
    print("| Images | demod_threads | n | moyenne (ms) | médiane (ms) | p95 (ms) | max (ms) | complet | SHA exact | RSS (o) |")
    print("|---|---:|---:|---:|---:|---:|---:|---|---|---:|")
    for p in sorted(out.glob("ffi_bench_*.json")):
        line = [l for l in p.read_text(encoding="utf-8", errors="replace").splitlines() if l.startswith("{")]
        if not line:
            print(f"| {p.name} | ÉCHEC | | | | | | | | |")
            continue
        j = json.loads(line[-1])
        f = j["process_frame"]
        print(
            f"| {j['width']}x{j['height']} | {j['demod_threads']} | {f['n']} | {f['mean_ms']:.3f} | "
            f"{f['median_ms']:.3f} | {f['p95_ms']:.3f} | {f['max_ms']:.3f} | {j['complete']} | {j['sha_match']} | {j['rss_bytes']} |"
        )
    print()

    print("## Banc JNI sous ART (app_process)\n")
    for r in ("f1080", "f4k"):
        p = out / f"jni_{r}.txt"
        if not p.exists():
            continue
        t = p.read_text(encoding="utf-8", errors="replace")
        checks = re.findall(r"^CHECK (ok  |FAIL) ", t, re.M)
        res = re.findall(r"^RESULT .*$", t, re.M)
        meas = re.findall(r"^MEASURE .*$", t, re.M)
        print(f"- {r} : {len([c for c in checks if c.startswith('ok')])}/{len(checks)} contrôles, "
              f"{res[0] if res else 'pas de RESULT'} ; {meas[0] if meas else ''}")
        for l in re.findall(r"^CHECK FAIL .*$", t, re.M):
            print(f"  - {l}")
    print()


if __name__ == "__main__":
    main(sys.argv[1])
