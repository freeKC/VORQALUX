# Pièces de l'essai croisé du lot A5 (FF1-H, sessions à types mêlés) — republication

**SIMULATION** : caméras synthétiques `vorqalux fast-synth` non calibrées (ni le téléphone, ni
l'écran) ; la chaîne logicielle est validée, jamais une marge physique ni un débit du téléphone.
**Aucune mesure.** La caméra synthétique est trop clémente avec l'égaliseur (rapport
`FF1_A5_types_meles.md`, § 5, limite 1) : cette réserve vaut pour tout chiffre ci-dessous.

Rapport : `docs/reports/FF1_A5_types_meles.md` (§ 4). Les bilans publiés au lot A5 (commit
`4c47c51`) venaient du binaire d'AVANT la correction des colonnes « 4 marqueurs » de `types.csv`
(rapport, § 6) ; ils sont REMPLACÉS par ceux-ci, produits le 2026-12-06 (lot G0, tâche
« republication ») avec le binaire final.

| Fichier | Contenu |
|---|---|
| `GA_bilan.txt`, `GA_bilan.json`, `GA_recepteurs.json` | G-A `c2:3x10,c2:0x6`, 12 Mio, 1 120 états émis, flous 0 et 0,4 ; E1, E3, E4 |
| `GC_bilan.txt`, `GC_bilan.json`, `GC_recepteurs.json` | G-C `c2:3x4,c2:2x3,c4:3x4,c8:0x5`, 512 Kio, 1 200 états émis, flous 0 et 0,4 ; E1, E2, E3, E4, E5' (`E5p`) |
| `PC_bilan.txt`, `PC_bilan.json`, `PC_recepteurs.json` | P-C `c2:3x10,c3:3x3,c4:3x1,c8:3x1,c12:3x1` (pour mémoire, hors registre), 256 Kio, 940 états émis, flou 0,4 ; E1, E3, E4 |
| `critere_e_variantes.md` | critère (e) au-delà d'une fenêtre (lot G0, autre tâche ; CALCUL) |

## Binaires (release, SHA-256)

| Binaire | SHA-256 |
|---|---|
| `vorqalux.exe` | `eb40b4445e3cfacb60e1c18404e84536068f465806d9fdea9e32a3b184d5d90a` |
| `vorqalux-tx.exe` | `8ca87af66e2db7e73097b6d5208665f3d5fef1866460cc6f14246fe0cb42cbf4` |
| `ff1-labreplay.exe` (`--ff1-run`) | `5fa457b05584bd1bd5790c3639698ba6a326416b500505e6a35554712da6ba16` |

Sources : `4c47c51` (lot A5, correction des colonnes « 4 marqueurs » comprise) plus le diff non
committé du critère (e) du lot G0 (`crates/sched`, `apps/desktop/src/fast_prod.rs` : prédiction et
avertissement de l'émetteur ; carrousel et états inchangés). `vorqalux.exe` et `vorqalux-tx.exe`
ont été construits par la tâche du critère (e) ; leurs SHA-256 ont été vérifiés avant, pendant et
après les essais, et aucune source Rust n'avait changé depuis leur construction.
`ff1-labreplay.exe` a été reconstruit contre les mêmes sources (`vq-sched`) avant les essais.
Python 3.11.9 pour le bilan.

**Bilans recalculés (relecture du lot G0, 2026-12-06).** Les `*_bilan.txt` et `*_bilan.json` ont été
refaits par le bilan corrigé (`tools/ff1h_croise_bilan.py`), sur les MÊMES décodages (dossiers de
travail ci-dessous, rien n'a été redécodé) : le point 4 du critère de G pour G-C (et P-C) porte
désormais sur D(r) des types ADMIS (D-k7), le D des types lus restant affiché (G-C : 760,1 et 759,4
dans les deux variantes, point 4 NON comme avant ; P-C : 1 155,2 contre 1 131,1 admis) ; les JSON
gagnent `rang` (null : essai croisé, ordre par échelle), `predits_absents` et `autres_prises` (vides) ;
le reste du contenu est identique (TEST : JSON comparés hors ajouts ; GA_bilan.txt inchangé
octet pour octet).

## Commandes (2026-12-06, PC de développement, dossiers de travail neufs hors dépôt)

```text
tools/ff1h_croise.sh --work <dossier>/P-C --program P-C --no-build --ff1-run          # 702 s
tools/ff1h_croise.sh --work <dossier>/G-A --program G-A --blurs "0 0.4" --no-build --ff1-run   # 1 706 s
tools/ff1h_croise.sh --work <dossier>/G-C --program G-C --blurs "0 0.4" --no-build --ff1-run   # ≈ 25 min, arrêté ; reprise 1 872 s
```

puis, pour chaque programme, `bilan.txt`, `bilan.json` et `recepteurs.json` du dossier de travail
copiés ici sous les préfixes `GA_`, `GC_`, `PC_`.

**G-C : essai repris.** Le premier lancement a été arrêté par le système (tâche d'arrière-plan
tuée, machine partagée, mémoire courte) pendant la caméra E4 au flou 0, après E1, E2 et E3 (deux
flous) complets. Les récepteurs restants (E4 et E5', flous 0 et 0,4) ont été filmés et décodés sur
la MÊME émission (mêmes `tx/` et `tx_txlog.jsonl`, rien de réémis) par les commandes de la boucle
du script, recopiées telles quelles (`fast-synth`, puis `fast-decode --neighbor-eq` et
`fast-decode` sans égaliseur), lancées en processus détaché ; `recepteurs.json` a été complété de
leurs quatre entrées, puis le bilan a été calculé par `tools/ff1h_croise_bilan.py --work .`.
Chaque caméra filme depuis le début de l'émission ; l'ordre des prises n'entre pas dans le calcul.

**Bilan.** `tools/ff1h_croise_bilan.py` modifié par cette republication : (1) la borne de
Clopper-Pearson d'un type sans bloc vu sur 4 marqueurs est `null` dans `bilan.json` (elle était
écrite `NaN`, qui n'est pas du JSON valide) ; (2) le décodage sans égaliseur est jugé aussi en
types admis (D-k2 sans la clause (a)), d'où une quatrième plage dynamique, « sans égaliseur,
types admis SIMULATION », et une troisième valeur entre parenthèses sur la ligne de chaque
récepteur.

**Compteur initial.** Chaque émission tire son compteur initial : les états vus par une caméra
diffèrent d'un essai à l'autre (exemple : E5' de G-C au flou 0,4, 60 blocs perdus sur 1 089 ici,
51 sur 1 086 dans l'essai du vérificateur du lot A5).

Aucun chemin privé : les dossiers cités dans les JSON sont relatifs au dossier de travail
(`rx/<récepteur>_b<flou>`).

**Bilans rejoués le 2026-12-06 (lot G0-bis : décisions D1 à D3 du registre de G).** Les six
`*_bilan.txt` et `*_bilan.json` ont été refaits par le bilan modifié (`tools/ff1h_croise_bilan.py`) sur
les MÊMES décodages (copies des dossiers de travail, rien de redécodé ; le bilan d'avant, rejoué sur
ces copies, redonne octet pour octet les fichiers versés jusque-là). **Aucune valeur ne change** (TEST :
JSON comparés champ par champ, aucun champ modifié ni retiré, seulement des ajouts) : mêmes statuts,
D, η, admissions sans la clause (a), plages (G-C : P = 67,0 en types lus aux deux flous ; en types admis,
67,0 au flou 0 et 7,2 au flou 0,4 ; G-A : 1,0 avec l'égaliseur, 4,4 sans), mêmes points du critère de G
et mêmes verdicts (PASS). Ce qui s'ajoute :
- **contiguïté par rang** (D3) : rang déduit de l'échelle (essai croisé : aucun rang écrit), deux
  récepteurs de même échelle étant de même rang ; chaque plage est écrite en **lecture retenue** et en
  **lecture stricte**, avec la phrase de la décision D3 (`lectures_P` du JSON). Ici, aucun rang ne
  compte deux récepteurs (E5 n'a pas été filmé) : les deux lectures sont égales partout ;
- **admission D-k2 complète** (D1) : clause (a) avec la GMI AVEC égaliseur (`ff1-run --neighbor-eq`,
  `rx/<récepteur>/ff1run_eq/`) ; l'essai croisé n'a jamais lancé cette commande : chaque type lu est
  « non jugeable (a) », la plage « types admis D-k2 » est « non calculable » et le point 4 de G-C et
  de P-C, désormais jugé sur D des types admis par D-k2 complète (0,0), reste NON (il l'était déjà) ;
  les admissions « SIMULATION » (sans la clause (a)) restent publiées à côté, inchangées ;
- la GMI de `ff1-run` sur E1 (sans égaliseur) est désormais écrite « GMI par type sans égaliseur …
  publiée » ; colonnes nouvelles par type (`R`, `gmi_egaliseur`, `gmi_produit`, `R_sur_gmi_egaliseur`,
  `clause_a`, `admis_D_k2`) et par récepteur (`D_admis_D_k2`, `types_admis_D_k2`, `rang_contiguite`,
  `comptes_D_k7`).

**Bilans rejoués de nouveau le 2026-12-06 (correction du lot G0-bis, après relecture adverse).**
Mêmes décodages (mêmes copies), bilan corrigé : **aucune valeur ne change** (TEST : JSON comparés
champ par champ aux fichiers versés juste avant, aucun champ modifié ni retiré). Ce qui s'ajoute :
- par récepteur, `gmi_egaliseur_recevable` et `gmi_egaliseur_motif` : la GMI avec égaliseur ne juge
  la clause (a) que si `ff1run_eq/verdict.json` atteste que le rejeu est la chaîne du verdict (ici :
  « GMI avec égaliseur absente », comme avant) ;
- par plage, `sans_prise_valide` (récepteurs filmés sans prise valide, comptés comme ne comptant pas ;
  aucun ici) et, pour une plage non calculable, sa `raison` ;
- dans le texte, la dernière ligne nomme la colonne jugée (`gmi_cellules_codees_bits`) et la
  condition de recevabilité.
Le bilan ne prend plus jamais E1 comme r_min (seul E1 qui compte : P non calculable) : aucun cas ici
(les P = 1,0 de G-A sont D(E1) / D(E3), E3 ayant le plus grand D).
