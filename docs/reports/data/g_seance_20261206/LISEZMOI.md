# Pièces de la séance G du 2026-12-06 (rapport : `docs/reports/G_seance.md`)

Archive des pièces LÉGÈRES de la séance G (22 h 33 à 23 h 27, Galaxy S24+ tenu à la main, décodage hors
ligne sur PC). Aucune capture, aucune image, aucun fichier portant le numéro de série du téléphone
(`run.json`, `finish.json`, `pull.json`, `commands.log`, `session.env` ne sont PAS copiés). Les bruts
restent dans le dossier de séance, noté `<séance>` (hors dépôt, 19,37 Gio) ; les calculs du rapport ont
été faits hors dépôt dans un dossier noté `<travail>`. Ce dossier est distinct de
`docs/reports/data/g_seance/` (registre FIGÉ et outils, dont le registre prend l'empreinte).

Natures : décodages et admissions = MESURE (captures réelles à la main, décodées hors ligne) ; P, S, η,
bornes et prédictions = CALCUL ; rejeux `ff1-run` = REJEU (référencé, hors ligne) ; les sorties du
bilan écrivent « SIMULATION » parce que l'outil a été écrit pour l'essai croisé : pour cette séance,
lire MESURE pour les décodages et les admissions, CALCUL pour P et S (`G_seance_mode_emploi.md` § 6).

## Binaires et textes figés (registre `docs/reports/data/g_seance/registre_G.json`)

| Pièce | SHA-256 |
|---|---|
| `vorqalux.exe` 0.1.0 (`<séance>/bin`) | `eb40b4445e3cfacb60e1c18404e84536068f465806d9fdea9e32a3b184d5d90a` |
| `vorqalux-tx.exe` 0.2.1 (`<séance>/bin`) | `8b5e8010f1a72bab5314ead97405127719f17aacbbaee6169ad35b8e735a9346` |
| `ff1-labreplay.exe` (`<séance>/bin`) | `ec1f1ae4395f35bddc41ad8fe12f8cd360a922cbf8159c0b34a6e957d0f7f3a0` |
| bilan gelé `<séance>/gel-ec2a81c/bilan/ff1h_croise_bilan.py` (égale à `tools/ff1h_croise_bilan.py` jusqu'au 2026-12-07, voir la note datée) | `bd6aec512d4be41fd8ca3290f94b5d7513998699c6709b895e9a4a0671c0116d` |
| fonction de prédiction `docs/reports/data/architectures_plan/apres_c0_registre.py` | `a3ba0a6cf5b7f70303c07dfe9fea69ecb4eea1694209ee880c4af11c089da406` |
| `registre_G.json` (FIGÉ le 2026-12-06 à 22 h 30, commit `ec2a81c`, commit de base `2886173`) | `eaff331a962dac1f1788f20df7a3a64b733c26922c0a978193355e029504e3b5` |

Les SHA-256 des trois binaires de `<séance>/bin` ont été relus le 2026-12-07 : identiques au registre.
`geler_registre_G.py --verifier` : code 0 avant et après l'écriture de cette archive (le 2026-12-07 ; à HEAD, voir la note datée en fin de fichier).

## Contenu

`manifeste.csv` donne, pour CHAQUE fichier, sa source (chemin dans `<séance>`, `<travail>` ou
`<journaux>` = dossier des journaux de la chaîne de décodage, hors dépôt), le SHA-256 de la source et
la transformation : « copie exacte » ; « chemin → <séance> » (le chemin absolu du dossier de séance
remplacé, seule modification) ; « extrait » (lignes choisies) ; « CRLF→LF » ; « U+2014 → trait d'union (2026-12-07) » (note datée). `SHA256SUMS.txt` : empreintes
des fichiers archivés (`sha256sum -c SHA256SUMS.txt` depuis ce dossier).

Par émission (`E20261206-223329-GC` = G-C, `E20261206-231249-GA` = G-A) :

- `bilan.json`, `bilan_sortie.txt` : bilan gelé, commande `python -I -X utf8
  <séance>/gel-ec2a81c/bilan/ff1h_croise_bilan.py --work <séance>/analyse/<émission>` (codes de retour :
  G-C 1, VERDICT FAIL de l'outil, qui n'est PAS le critère de G ; G-A 0). Recalculé le 2026-12-07 sur une
  copie des entrées : identique octet pour octet aux fichiers de la séance (`calculs/rebilan_controle.txt`) ;
  la copie archivée `bilan_sortie.txt` de G-C en diffère depuis le 2026-12-07 par un caractère (note datée).
- `recepteurs.json` : disposition écrite par `analyse_G.py` (première prise valide de chaque récepteur,
  rangs, décisions D1 à D5) ; aucune « autre prise », aucun récepteur filmé sans prise valide.
- `decoder.sh` : les commandes exactes de décodage (chemins remplacés) ; `decoder_journal.log` : code de
  retour de chaque commande ; `decoder_journal.debut` / `.fin` : heures de la chaîne.
- `emission_start_end.jsonl` : lignes `start` et `end` du journal de l'émetteur (extrait : première et
  dernière ligne ; le journal complet, 27 264 543 et 8 753 205 octets, reste dans `<séance>`) ;
  `emission_tx_out.txt`, `emission_report.json` : bilan de l'émetteur ; `emission.json` : déclaration de
  l'émission par les outils de séance (lancement, arrêt, SHA-256 du fichier et de l'émetteur, chemins
  remplacés).
- `<prise>/` : `check.txt` (contrôle de la prise), `emission_prise.json` (émission avant et après la
  prise) ; `dec_eq/` = VERDICT (`vorqalux fast-decode --expect-sha256 <SHA> --neighbor-eq`), `dec/` = sans
  égaliseur (publié), `dec_xd/` = `--types exclude-densest` (prises 1920 × 1080, condition 5) : chacun
  `summary.txt`, `summary.json`, `types.csv`, `codes.csv`, `reprise.json` (une seule capture : décodage à
  froid) et le journal `<sous-dossier>.log` ; `ff1run_eq/` (`ff1-labreplay ff1-run --neighbor-eq --codes
  affiche --fast-decode <prise>/dec_eq/rapport` : GMI avec égaliseur, clause (a), D1) et `ff1run/` (sans
  égaliseur) : `verdict.json`, `types_rejeu.csv`, `summary.txt`, journal ; `produit_rejeu.csv` quand le
  rejeu rend le code 4 (GC-E3 et GA-E3 avec égaliseur, GC-E2 sans égaliseur) : il explique l'écart.

`net_etoile/` : NET*(E1), commande du registre (`decodage.net_etoile_E1`) lancée le 2026-12-07 avec le
`ff1-labreplay.exe` gelé, une prise à la fois (`net_etoile.sh`) : `ff1-run --capture <prise E1> --file
<fichier> --txlog <prise>/tx_log.jsonl --out <d> --codes tous` sur GC-E1 et GA-E1 (codes de retour 0 et
0, 122,5 s et 134,6 s) ; `verdict.json`, `types_rejeu.csv`, `blocks.csv` (rejeu en coset de chaque code),
`ff1_blocks.csv`, `gmi.csv`, `summary.txt`, journal.

`calculs/` (CALCUL sur les fichiers ci-dessus, scripts dans `scripts/`, tous lancés avec `python -I -B
-X utf8`, lecture seule de `<séance>`) :

- `releves.json` (`releves.py <séance> releves.json`) : continuité des journaux d'émission (lignes, types
  de lignes, numéros d'état et compteurs contigus, étiquette, programme, états prolongés par tranche de
  1 000 états), par prise l'échelle médiane
  des images verrouillées (colonne `echelle` de `dec_eq/rapport/images.csv`, définitions de
  `geometrie.py` de C0 : médiane, éq. 4K = échelle × 3840 / largeur), étendue, dérive, horodatages de
  l'émission avant et après la prise ; relevé des cadrages (`<séance>/<étape>-cadrage-*/cadrage.json`).
- `cadrages.csv`, `geometrie_prises.csv`, `predictions_echelle_mesuree.csv` (`tables.py <travail>`).
- `predictions.json` (`predictions.py <dépôt> <séance> releves.json predictions.json`) : la fonction
  figée exécutée telle quelle (SHA-256 contrôlé contre le registre) à l'échelle médiane MESURÉE de chaque
  prise ; règle unique, variantes prudente et sans égaliseur, D*(r) du menu.
- `calculs_rapport.json` (`calculs.py <séance> <travail> calculs_rapport.json`, lancé depuis la racine
  du dépôt ; révisé le 2026-12-07 après relecture) : planchers de D-k7, η et η^menu, NET D5 par type et
  par prise, décomposition de P, P prédite à l'échelle mesurée (`P_predite_echelle_mesuree`), NET*(E1)
  et S dans trois lectures nommées (`net_etoile → lectures` ; borne de Clopper-Pearson par la fonction
  `cp_haute` importée, en lecture seule, de la copie gelée du bilan), fourchette de débit de fichier de
  G-A des types admis (texte gelé) et des types prédits (information), et une lecture HORS RÈGLE (GMI non
  recevable prise telle quelle), publiée en information seulement.
- `appareil.json` (`appareil.py <séance> appareil.json`) : appareil, version d'Android, application,
  caméra, définition, réglages et octets par pixel de chaque prise, extraits champ par champ de
  `<séance>/<prise>/capture/<set>/meta.json` et `stats.json` (SHA-256 des sources donnés ; ces fichiers
  ne sont pas copiés) ; le numéro de série n'est pas lu, et le script refuse d'écrire s'il apparaît.
- `rebilan_controle.txt` : recalcul du bilan gelé sur une copie des entrées, sorties identiques.

`scripts/archiver.py <séance> <journaux> <travail> <dépôt>` a écrit cette archive (contrôle de chaque
fichier : ni numéro de série, ni motif R + 10 caractères, ni dossier utilisateur, ni adresse
électronique ; aucun fichier de plus de 2 Mo).

## Limites de l'archive

- Les sorties des outils ont été copiées telles quelles : elles portent leur propre typographie (dont
  l'étiquette « REJEU » de `fast-decode`, qui désigne ici le décodage hors ligne d'une capture réelle) ;
  seule exception, le tiret cadratin écrit par les outils figés, remplacé le 2026-12-07 (note datée).
- Le bilan ne peut pas être relancé depuis cette archive seule : il lit aussi `tx_txlog.jsonl` (27 Mo pour
  G-C) et `images.csv` de chaque décodage, restés dans `<séance>`.
- La vitesse du centre de l'image (géométrie) n'est pas calculée : NOT RUN (voir le rapport, § 9).

## Note du 2026-12-07 : retrait du tiret cadratin

Le 2026-12-07, par délégation du propriétaire, le caractère U+2014 (tiret cadratin) a été remplacé par
un trait d'union dans 55 fichiers texte de cette archive, tous des sorties des binaires ou des outils
figés de la séance (`emission_tx_out.txt`, `emission_report.json`, `emission_start_end.jsonl`,
`check.txt`, journaux `*.log`, `summary.txt`, `bilan_sortie.txt` de G-C) : tiret entouré d'espaces
remplacé par un trait d'union entouré d'espaces, tiret isolé par un trait d'union, aucun autre
changement (TEST : chaque fichier est l'ancien contenu soumis à cette seule règle). Ces pièces ne sont
donc plus identiques octet pour octet aux sorties des binaires.

- `manifeste.csv` le déclare pour chacune : transformation « U+2014 → trait d'union (2026-12-07) »,
  ajoutée à la précédente. La colonne source et ses SHA-256 ne changent pas : ils désignent toujours les
  fichiers de `<séance>`, `<journaux>` ou `<travail>`, restés intacts. `SHA256SUMS.txt` a été recalculé
  le même jour (mêmes fichiers, même ordre, même format).
- La version archivée d'origine se lit au commit `78e772c` (étiquette `seance-G-registre-verifie`) ;
  `scripts/archiver.py` reproduit l'archive d'AVANT ce remplacement, la substitution s'applique ensuite.
- Les empreintes de `calculs/rebilan_controle.txt` (sorties « séance » et « recalculée ») désignent les
  fichiers de la séance et restent exactes. La copie archivée `E20261206-223329-GC/bilan_sortie.txt`
  en diffère par ce seul caractère : son SHA-256 est désormais
  `8d49c230151a8f76ae1877abb8715f88092929306c72fd0cb0af0769c7025a30` (au lieu de `36650585…fff34f1a`,
  celui de la source).
- `tools/ff1h_croise_bilan.py` du dépôt diffère depuis de la copie gelée
  `<séance>/gel-ec2a81c/bilan/ff1h_croise_bilan.py` par sa seule ligne 655 (même remplacement, dans un
  message affiché ; SHA-256 du fichier du dépôt :
  `3e2fa11f6f282e1787f6e6a0fc07d735caa62276f7872ba32cf3df51a3e65abb`). L'empreinte `bd6aec51…0116d`
  du tableau ci-dessus est celle de la copie gelée, inchangée.
- Registre : `docs/reports/data/g_seance/registre_G.json` n'a pas changé (identique à l'octet), et il
  n'est pas « réparé ». `geler_registre_G.py --verifier` rend 0 au commit étiqueté
  `seance-G-registre-verifie` (`78e772c`). À partir de ce remplacement, il ne concorde plus à HEAD, puisque
  des fichiers dont il prend l'empreinte ont changé : écart `git/empreinte_sources` (et « arbre
  modifié » tant que le remplacement n'est pas committé). Le plan `lab/campaigns/seanceG/plan_G.tsv` est
  resté identique à l'octet, et le texte gelé que l'outil recalcule a été remis à l'identique (échappement
  dans `geler_registre_G.py`) : la vérification partielle `--verifier --sans-binaires --sans-sources`
  rend 0 (TEST du 2026-12-07) ; la vérification avec les binaires n'a pas été relancée (NOT RUN).
