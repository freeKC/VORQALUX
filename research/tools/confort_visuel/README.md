# research/tools/confort_visuel : caractérisation photométrique des séquences affichées

Outil de la ligne REC-CONF-02 (arbitrage du 2026-12-06, § 5). Analyse et résultats :
`research/reports/CONFORT_VISUEL_analyse.md`. Sorties archivées : `research/reports/data/confort_visuel/`.

Nature : CALCUL sur les valeurs de pixels (sRGB supposé). Aucune grandeur de l'écran physique
(luminance en cd/m², rétroéclairage, temps de réponse, cadence réellement tenue) n'est mesurée ;
l'option `--reponse-ms` est une SIMULATION. Ni certification, ni avis médical ; aucun profil n'est
qualifié par cet outil.

Version 1.1.0 (2026-12-06), après relecture adverse de la version 1.0.0 : exception du motif fin
jugée localement (fenêtre d'environ 1° autour de chaque pixel, à chaque rafraîchissement) et non
plus pour toute la séquence ; toutes les positions du champ de 10° examinées (pas de 1 px) ; mode
« css » à l'échelle de la Note 1 (0,1° = 3,41 px). La version 1.0.0 et ses faux négatifs sont
archivés dans `research/reports/data/confort_visuel/outil_1_0_0/`.

## Fichiers

| Fichier | Rôle |
|---|---|
| `caracteriser.py` | Outil (ligne de commande et fonction `analyser`) ; table `DEFINITIONS` (D1 à D16) |
| `synthese.py` | Séquences de synthèse à résultat connu (aplat, alternances, rouge, damiers, zone mixte, deux blocs, binaire dense, programme mêlé) |
| `test_caracteriser.py` | 28 essais automatiques (unittest) |
| `generer_archives.py` | Exécute l'outil sur 21 cas et écrit les sorties archivées |
| `controle_sensibilite.py` | Fausse chaque constante de seuil à son tour et vérifie qu'un essai échoue |
| `rejouer_1_0_0.py` | Rejoue la version 1.0.0 archivée sur les cas ajoutés (résultat négatif conservé) |

## Emploi

Python 3.11, NumPy ; OpenCV pour la seule lecture des PNG. Depuis la racine du dépôt :

```
python -E -P -B -X utf8 research/tools/confort_visuel/caracteriser.py ENTREE --hz F [options]
```

- `ENTREE` : dossier de PNG numérotés (ordre numérique ; `frames.json` avec `refresh_hz` lu s'il
  existe), fichier `.npy` de forme (T, H, W) ou (T, H, W, 3|4) en codes sRGB 8 ou 16 bits ou en
  flottants dans [0, 1], ou fichier brut d'images de luminance 8 bits concaténées (`--dims LxH`).
- Cadence : par défaut une image par rafraîchissement ; `--tenue H` (chaque image est un état
  tenu H rafraîchissements) ; `--etats-par-seconde R` (tenues inégales si F / R n'est pas entier).
- Géométrie : `--geometrie reference` (défaut : image vue en 1024 × 768, Note 1 de WCAG 2.2),
  `css` (un pixel d'image = un pixel de la Note 1 : champ de 341 × 256 px, 0,1° = 3,41 px), ou
  physique avec `--pas-mm P` (ou `--largeur-mm`) et `--distance-mm D` (technique G176, formule 2).
  L'échelle du pixel CSS de 0,0213° (96 ppi) s'obtient avec `--pas-mm 0.264583 --distance-mm 711.7`.
- Champ de 10° : `--pas-champ S` (défaut 1 : toutes les positions) ; avec S > 1, la
  sous-estimation maximale de la part simultanée due au pas est publiée dans le JSON.
- Autres : `--zones CxL` (défaut 8x8), `--reponse-ms T`, `--decimation K`, `--max-images N`,
  `--lineaire`, `--json F`, `--texte F`.

Essais : `python -E -P -B -X utf8 -m unittest discover -s research/tools/confort_visuel -p "test_*.py" -v`.

Contrôle de sensibilité : `python -E -P -B -X utf8 research/tools/confort_visuel/controle_sensibilite.py`.

Archives : `python -E -P -B -X utf8 research/tools/confort_visuel/generer_archives.py --sortie research/reports/data/confort_visuel/sorties`.

Les options `-E -P -B` remplacent `-I` sur le poste de l'équipe : avec `-I`, Python ignore le
dossier des paquets de l'utilisateur, où NumPy et OpenCV sont installés. `-E` ignore les variables
`PYTHON*`, `-P` n'ajoute ni le dossier courant ni celui du script au chemin d'import, `-B` n'écrit
aucun dossier `__pycache__`.
