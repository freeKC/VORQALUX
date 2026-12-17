"""CALCUL des tailles et débits NET du format FF1 v1 (lot L3, ADR 0012, « Débits visés »).

Kio/s NET = symboles de données par état × 256 × états/s ÷ (1 + ε) × 0,998 ÷ 1024.
Tailles recalculées ici de façon indépendante de la crate (mêmes règles que FORMAT.md §3, §5.1 et
geometry.rs) ; le script s'arrête si elles diffèrent des valeurs figées par les tests.
"""
import csv
import sys

CODES = {0: (18720, 6240, 3, "1/3"), 1: (16576, 8288, 4, "1/2"), 2: (18088, 10336, 5, "4/7")}


def axis(n, p=8):
    return 0 if n <= p // 2 else (n - p // 2 - 1) // p + 1


def sizes(L, H, M, c):
    cols, rows = (L - 20 * M) // c, (H - 20 * M) // c
    cells = cols * rows
    pilots = axis(cols) * axis(rows)
    return cols, rows, cells, pilots, cells - pilots


def main(out):
    rows = []
    for (L, H) in [(3200, 2000), (3840, 2160)]:
        for M in (20, 12):
            for c in (2, 3):
                cols, rws, cells, pilots, d = sizes(L, H, M, c)
                for code, (n, k, m, rate) in CODES.items():
                    B = d // n
                    pad = d - B * n
                    sym = B * m - 1
                    eps_list = [("p0", {0: 0.003, 1: 0.002, 2: 0.004}[code]),
                                ("defaut10", 0.10),
                                ("adr", {0: 0.10, 1: 0.068, 2: 0.10}[code])]
                    for sps in (14.475, 15.0):
                        for ename, eps in eps_list:
                            brut = sym * 256 * sps / 1024
                            net = sym * 256 * sps / (1 + eps) * 0.998 / 1024
                            rows.append(dict(screen=f"{L}x{H}", module=M, cell_px=c, cols=cols,
                                             rows=rws, cells=cells, pilots=pilots, data_cells=d,
                                             code=code, n=n, k=k, rate=rate, m=m, blocks=B,
                                             padding_bits=pad, data_symbols=sym,
                                             states_per_s=sps, eps_name=ename, eps=eps,
                                             brut_kio_s=round(brut, 1), net_kio_s=round(net, 1)))
    # Contrôles contre les valeurs de l'ADR (table D4, Débits visés) et des tests.
    def get(**kw):
        for r in rows:
            if all(r[a] == b for a, b in kw.items()):
                return r
        raise KeyError(kw)
    r = get(screen="3200x2000", module=20, cell_px=2, code=0, states_per_s=14.475, eps_name="defaut10")
    assert (r["data_cells"], r["blocks"], r["padding_bits"], r["data_symbols"]) == (1102500, 58, 16740, 173)
    assert r["net_kio_s"] == 568.0, r
    r = get(screen="3200x2000", module=20, cell_px=2, code=1, states_per_s=14.475, eps_name="adr")
    assert (r["blocks"], r["data_symbols"], round(r["net_kio_s"])) == (66, 263, 889), r
    r = get(screen="3200x2000", module=12, cell_px=2, code=2, states_per_s=14.475, eps_name="adr")
    assert (r["blocks"], r["data_symbols"]) == (70, 349), r
    with open(out, "w", newline="", encoding="utf-8") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0].keys()), lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    for r in rows:
        if r["screen"] == "3200x2000" and r["eps_name"] != "p0":
            print(r["module"], r["cell_px"], r["code"], r["blocks"], r["padding_bits"],
                  r["data_symbols"], r["states_per_s"], r["eps_name"], r["eps"],
                  r["brut_kio_s"], r["net_kio_s"])


if __name__ == "__main__":
    main(sys.argv[1])
