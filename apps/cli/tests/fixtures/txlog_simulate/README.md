# Fixture : journal `--txlog` réel de `vorqalux-tx simulate`

Nature : **simulation, sans écran** (sous-commande cachée `simulate` de `vorqalux-tx` : vrai
diffuseur, vraie instrumentation, horloge de présentation simulée ; aucune fenêtre, aucun GPU,
aucune heure UTC). Ce n'est pas une mesure.

| Fichier | Taille | SHA-256 |
|---|---:|---|
| `journal.jsonl` | 175 197 o (482 lignes : `start`, 480 `present`, `end`) | `59b2b22833014d93537064fe30e5d16702cabe7bcf27e15f10a7f05ca063e6dd` |
| `bilan.json` | 4 616 o | `2fc5204f9303ba1c3866956e203671110f770cb046cb56620548a8b6a702474d` |

Produits le 2026-12-02 par `vorqalux-tx` construit depuis le commit `235c5ff`
(`apps/desktop` sans modification locale), profil `dev`, sous Windows (Git Bash). Le commit
suivant sur `apps/desktop` (`5eba850`, garde d'arrêt de la fenêtre de diffusion) ne modifie que
`apps/desktop/src/app.rs`, sans toucher au bilan ni au journal.

```bash
source tools/env.sh
export CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/wf-cloture
cargo build -p vorqalux-tx
seq -w 1 10000 > echantillon.txt      # 60 000 octets, SHA-256 1003afad74b5a1b7f55dca150f42d888bf9fda72575848882c3a55d0001afc01
$CARGO_TARGET_DIR/debug/vorqalux-tx.exe simulate echantillon.txt --seconds 4 --hz 120 \
    --underflow-every 97 --missed-every 113 --report bilan.json --txlog journal.jsonl
```

Sortie de la commande (extrait) : 480 présentations sur 4,025 s, 475 logiques, 5 prolongées
faute d'image prête, 4 rafraîchissements manqués estimés ; voie B 40 états (675 paquets de
données), H, V, D 80 états chacune (1 350) ; journal de 482 lignes, 175 197 o, 0 ligne perdue.

Contenu : `run_id`, `manifest_id` (empreinte du fichier ci-dessus), `t_ns` (QPC du poste de
développement), `qpc_frequency_hz` ; aucun chemin absolu, aucune donnée personnelle. Le bilan
porte `txlog.path = "journal.jsonl"` (chemin relatif donné à la commande).

Utilisée par `apps/cli/tests/txlog_fixture.rs` : chaque ligne `present` est lue par le schéma de
la CLI (`PresentLine`) et restituée à l'identique ; `analyze-trace` la lit sans ligne invalide ;
le journal de `vorqalux sim` a les mêmes clés. Régénérer la fixture si le format du journal de
`vorqalux-tx` change (le contrat `docs/TRACE_FUNNEL.md` §6.2 fait foi).
