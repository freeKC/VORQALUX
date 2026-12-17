# Confort et sécurité visuelle : analyse des critères et outil de caractérisation (lot ETU-1)

Date : 2026-12-06. Piste RECHERCHE. Lignes de backlog : REC-CONF-01 (analyse des critères et des
méthodes) et REC-CONF-02 (outil de caractérisation des séquences affichées). Texte de référence :
`docs/DIRECTIVE_2026-12-06_arbitrage_profil_universel.md`, cité « arbitrage § n » et « complément
du 2026-12-06 ».

Pièces : notes de lecture dans `research/reports/data/confort_visuel/notes/` (une par source), journal
des essais `research/reports/data/confort_visuel/essais.txt`, sorties archivées
`research/reports/data/confort_visuel/sorties/`, outil `research/tools/confort_visuel/`.

**Ce rapport n'est ni un avis médical ni une certification. Il ne qualifie aucun profil, ne promet
aucune innocuité et ne fixe aucun seuil d'acceptation.**

## 0. Statuts et étiquettes

Statuts (ADR 0015, § U8, OU-5) :

- EXIGENCE FERME (arbitrage § 5) : le confort visuel est une exigence de produit ; une luminance
  globale constante n'est pas supposée suffire ; aucun profil n'est présenté comme qualifié pour le
  grand public sans évaluation appropriée ; les démonstrations Web demandent une action volontaire
  avant le démarrage du signal optique et proposent un arrêt immédiatement accessible.
- EXIGENCE FERME de travail : conduire l'analyse des critères et écrire les outils. Ce rapport et
  l'outil en sont la première exécution.
- EXIGENCE FERME de travail, aussi (arbitrage § 5 ; ADR 0015, § U8.2, OU-5) : explorer les
  modulations à densité constante, les contraintes de transition spatiale et temporelle et la
  répartition des variations lumineuses ; mesurer les compromis entre débit, contraste optique,
  robustesse et confort. Ligne REC-CONF-03, à venir (NOT RUN) ; le § 10 n'en est que la liste de
  départ, pas une option.
- OBJECTIF EXPÉRIMENTAL : les résultats de ces travaux (caractérisations, compromis).
- DÉCISION APRÈS MESURES : seuils chiffrés d'acceptation de CU-12 et méthode de mesure sur l'écran
  physique (ADR 0015, § U8.3, ligne « OU-5 reste », propriétaire avec un avis compétent).

Étiquettes : TEST (essai automatique à résultat connu d'avance), SIMULATION (séquence synthétique,
modèle), CALCUL (déduit des textes et des paramètres lus dans le code), HYPOTHÈSE, NOT RUN. Aucune
MESURE physique n'est rapportée ici. Les critères des essais ont été écrits avant leur exécution
(`research/tools/confort_visuel/test_caracteriser.py`, en-tête et commentaires de chaque essai).

Ce qui, dans ce rapport, rend l'arbitrage applicable sans être écrit par le propriétaire est marqué
« précisé par délégation, révisable par le propriétaire ».

Révision du 2026-12-06, après relecture adverse de la première version (outil 1.0.0). Corrigé :
deux faux négatifs de l'outil (exception du motif fin décidée pour toute la séquence ; positions du
champ de 10° balayées au quart du champ) et une échelle incohérente du mode « css » (champ à
0,0293° par pixel, côté de 0,1° à 0,0213° par pixel) ; ajoutés : le résultat négatif connu du
dépôt sur l'arrêt de la fenêtre de diffusion (§ 6), la commande complète du rendu hors écran et ses
contraintes (§ 9), la frontière de la convention de comptage (§ 4.4), le faux positif connu du
rouge très sombre (§ 7), le contrôle de sensibilité archivé (§ 8.1). L'outil passe en version
1.1.0 ; tous les cas archivés ont été régénérés. Les résultats de la version 1.0.0 ne sont plus
cités, sauf comme résultat négatif de l'outil lui-même (§ 8.3).

## Résumé

1. WCAG 2.2, critère 2.3.1 (niveau A) : un contenu passe s'il ne flashe pas plus de trois fois par
   seconde, OU si les flashs simultanés occupent au plus 25 % de tout champ visuel de 10° à la
   distance de vision typique. Flash général : paire de changements opposés de luminance relative
   d'au moins 0,10, l'image la plus sombre étant sous 0,80. Flash rouge : paire de transitions
   impliquant un rouge saturé. Exception : un motif fin et équilibré (bruit blanc, damier) dont les
   éléments mesurent moins de 0,1° ne dépasse pas les seuils (§ 2).
2. Le critère 2.3.2 (AAA) interdit tout flash de plus de trois par seconde, « even a single
   flashing pixel » : un signal de données renouvelé 7,5 à 20 fois par seconde y contrevient par
   construction (CALCUL, § 4).
3. Pour une modulation binaire noire et blanche tirée au hasard, chaque changement d'état fait
   basculer environ la moitié des cellules de toute la plage (0 vers 1 ou 1 vers 0) : sans
   l'exception, la surface simultanée (environ 50 % d'un champ placé dans la zone de données)
   dépasse 25 % à chaque état, donc plus de trois flashs par seconde dès 7 changements d'état en
   moins d'une seconde (CALCUL, confirmé par SIMULATION).
4. L'exception du motif fin dépend de la taille angulaire des cellules, donc du pas de l'écran et de
   la distance de vision : des cellules de 2 px restent sous 0,1° au-delà de 11 à 29 cm selon
   l'écran supposé ; des cellules de 8 px, au-delà de 43 cm à 1,14 m (CALCUL sous HYPOTHÈSES de
   géométrie, § 4.3). Les types robustes à grosses cellules, candidats au profil universel, sont
   donc ceux qui sortent le plus tôt de l'exception.
5. Une luminance globale constante ne suffit pas, et cela se montre : un damier de cases de 32 px
   inversé 15 fois par seconde garde une luminance globale exactement constante et dépasse le seuil
   (TEST t07) ; le même damier en cases de 2 px relève de l'exception (TEST t08), pas en cases de
   4 px (TEST t09). Une zone grossière placée à côté d'un motif fin dépasse le seuil pour son
   propre compte (TEST t10) : l'outil juge l'exception localement, jamais pour toute l'image
   (interprétation D8, précisée par délégation, révisable par le propriétaire).
6. Ne peuvent pas être jugés sans mesure : la luminance réelle de l'écran (les seuils de l'UIT-R
   sont en cd/m²), la géométrie réelle (pas du pixel, distance), le comportement temporel de la
   dalle et du rétroéclairage, les motifs réguliers des rendus réels, l'aperçu caméra du récepteur
   (§ 3 et § 9).
7. Outil écrit : `research/tools/confort_visuel/caracteriser.py` (version 1.1.0), avec 16 définitions
   explicites (D1 à D16) qui disent ce qui est texte des sources, approximation ou interprétation.
   28 essais automatiques passent (TEST) ; chaque constante de seuil faussée fait échouer au moins
   un essai (contrôle de sensibilité archivé) ; 21 cas archivés, reproduits deux fois octet pour
   octet.
8. Application aux images réellement émises (P0, FF1, FF1-H) et mesure sur écran : NOT RUN. Le chemin
   hors écran de FF1 et l'export d'images de P0 existent dans le code (§ 9).
9. Arrêt immédiat : non démontré sur l'émetteur de bureau. Une fenêtre de diffusion qui ne se ferme
   pas a été signalée le 2026-12-02 et n'est pas élucidée (résultat négatif connu du dépôt, § 6).

## 1. Sources lues

Toutes lues le 2026-12-06. Notes détaillées : `research/reports/data/confort_visuel/notes/`.

| Source | Adresse | Statut lu | Note |
|---|---|---|---|
| WCAG 2.2, Recommandation du W3C | https://www.w3.org/TR/WCAG22/ | Recommandation du 12 décembre 2024 ; texte intégral lu | `01_wcag22_recommandation.md` |
| Understanding SC 2.3.1 | https://www.w3.org/WAI/WCAG22/Understanding/three-flashes-or-below-threshold.html | non normatif, mis à jour le 17 septembre 2025 ; lu | `02_wcag22_understanding_2_3_1.md` |
| Understanding SC 2.3.2 | https://www.w3.org/WAI/WCAG22/Understanding/three-flashes.html | non normatif, mis à jour le 9 mars 2026 ; lu | `03_wcag22_understanding_2_3_2.md` |
| Technique G19 | https://www.w3.org/WAI/WCAG22/Techniques/general/G19 | non normative ; lue | `04_wcag22_technique_g19.md` |
| Technique G176 | https://www.w3.org/WAI/WCAG22/Techniques/general/G176 | non normative ; lue | `05_wcag22_technique_g176.md` |
| Technique G15 | https://www.w3.org/WAI/WCAG22/Techniques/general/G15 | non normative ; lue | `06_wcag22_technique_g15.md` |
| Rec. UIT-R BT.1702-3 (11/2023) | notice https://www.itu.int/rec/R-REC-BT.1702-3-202311-I/en ; fichiers lus https://www.itu.int/dms_pubrec/itu-r/rec/bt/R-REC-BT.1702-3-202311-I!!MSW-E.docx et https://www.itu.int/dms_pubrec/itu-r/rec/bt/R-REC-BT.1702-3-202311-I!!PDF-E.pdf | en vigueur ; texte anglais lu (figures non lues) | `07_uit_r_bt1702_3.md` |
| CIE TN 006:2016 | https://files.cie.co.at/Pubs/TN/CIE_TN_006-2016.pdf | lue en partie (portée, définitions, mesures, § 4.2.2 et § 4.2.3) | `08_cie_tn006_2016.md` |
| IEEE Std 1789-2015 | https://standards.ieee.org/ieee/1789/4479/ | page lue : « Inactive-Reserved Standard », inactivée le 2026-03-26, publiée le 2015-06-05 ; texte et seuils de la norme NON lus (payant) : NON VÉRIFIÉ | `09_ieee_1789_2015.md` |
| WCAG 2.0, Recommandation du W3C (11 décembre 2008), seuils de flash, Note 3 | https://www.w3.org/TR/WCAG20/ (glossaire, « general flash and red flash thresholds ») | historique, remplacé ; seule la définition des seuils et sa Note 3 (flash rouge) ont été relues | `12_wcag20_flash_rouge.md` |
| Présentation Miller et Lehman (2015) sur IEEE 1789 | https://www.energy.gov/sites/default/files/2022-11/ssl-miller-lehman_flicker_lightfair2015.pdf | source secondaire ; lue | `10_doe_miller_lehman_2015.md` |
| ISO 9241-391 | https://www.iso.org/standard/56350.html | NON VÉRIFIÉ (accès refusé, texte payant) | `11_iso_9241_391_non_verifie.md` |

Non consultés : les outils d'analyse cités par le W3C (Harding FPA, PEAT), les lignes directrices
des régulateurs nationaux de la télédiffusion, la littérature médicale. Aucun de ces manques n'est
comblé par supposition.

## 2. Ce que disent exactement les critères

### 2.1 WCAG 2.2 : critères et définitions

| Élément | Texte (citation) ou contenu | Source |
|---|---|---|
| 2.3.1, niveau A | « Web pages do not contain anything that flashes more than three times in any one second period, or the flash is below the general flash and red flash thresholds. » | WCAG 2.2, § 2.3.1 |
| 2.3.2, niveau AAA | « Web pages do not contain anything that flashes more than three times in any one second period. » | WCAG 2.2, § 2.3.2 |
| Flash | « a pair of opposing changes in relative luminance that can cause seizures in some people if it is large enough and in the right frequency range » | glossaire |
| Seuils : nombre | « no more than three general flashes and / or no more than three red flashes within any one-second period » | glossaire, seuils |
| Seuils : surface | « the combined area of flashes occurring concurrently occupies no more than a total of .006 steradians within any 10 degree visual field on the screen (25% of any 10 degree visual field on the screen) at typical viewing distance » | glossaire, seuils |
| Flash général | paire de changements opposés de luminance relative « of 10% or more of the maximum relative luminance (1.0) where the relative luminance of the darker image is below 0.80 » | glossaire, seuils |
| Flash rouge | « any pair of opposing transitions involving a saturated red » ; Note 3 : un des états a R/(R + G + B) ≥ 0,8 et la différence entre états dépasse 0,2 dans le diagramme CIE 1976 UCS | glossaire, seuils ; Understanding 2.3.1 (formules u', v' et matrice sRGB vers XYZ) |
| Exception | « Flashing that is a fine, balanced, pattern such as white noise or an alternating checkerboard pattern with "squares" smaller than 0.1 degree (of visual field at typical viewing distance) on a side does not violate the thresholds. » | glossaire, seuils |
| Transition | « the change in relative luminance [...] between adjacent peaks and valleys in a plot of relative luminance [...] measurement against time. A flash consists of two opposing transitions. » | glossaire, seuils, Note 2 |
| Luminance relative | L = 0,2126 R + 0,7152 G + 0,0722 B ; composante linéarisée : c ≤ 0,04045 : c / 12,92, sinon ((c + 0,055) / 1,055)^2,4 ; c = code 8 bits / 255 ; couleurs tramées à la source : moyennes des composantes | glossaire, « relative luminance », Notes 1 à 4 |
| Comptage | sept transitions = 3,5 flashs, refusé ; six transitions = trois flashs, admis | G19 |
| Non-interférence | 2.3.1 s'applique à tout le contenu de la page, y compris ce qui ne sert pas à la conformité ; une page qui ne peut pas être conforme ne peut pas figurer dans une déclaration de conformité | WCAG 2.2, § 5.2.5 |

### 2.2 Surfaces, angle de vue et distance

- Champ de 10° : « 341 x 256 pixel rectangle anywhere on the displayed screen area when the content
  is viewed at 1024 x 768 pixels », pour un écran de 15 à 17 pouces vu à 22 à 26 pouces (Note 1 des
  seuils). L'Understanding le transpose en 341 × 256 pixels CSS, soit 87 296 pixels CSS ; un pixel
  CSS vaut environ 0,0213° (glossaire de l'Understanding).
- Écran connu (G176, formule 2) : rectangle de 10° × 7,5° ; largeur = distance × 0,1745, hauteur =
  distance × 0,1309, converties en pixels par le pas de l'écran ; la surface admise est le quart.
  L'exemple de G176 prend « the closest distance that a person can stand ».
- Distance réelle : « The specification cannot account for the actual viewing distance that a
  person chooses. Users that are closer to their screens than the idealized viewing distance will
  be affected by flashing areas that normatively pass. » (Understanding 2.3.1).
- Échelle : « Content should be analyzed at the largest scale at which a user may view the
  content » (Understanding 2.3.1). Un signal plein écran s'analyse en plein écran.
- Deux échelles incompatibles coexistent dans les textes. À l'échelle de la Note 1 (champ de
  341 px pour 10°, soit environ 0,0293° par pixel, 75 à 85 ppi), 0,1° vaut 3,41 px. À l'échelle du
  pixel CSS du glossaire de l'Understanding (0,0213°, 96 ppi), 0,1° vaut 4,69 px et le champ de 10°
  mesure 469 × 352 px (CALCUL : 341 / 100 ; 0,1 / 0,0213 ; 10 / 0,0213 et 7,5 / 0,0213). La Note 1
  dit sa propre échelle « more conservative than the nominal CSS pixel resolution of 96 ppi ».
  Prendre le champ à une échelle et le côté de 0,1° à l'autre serait prudent pour la surface et
  permissif pour l'exception. L'outil prend les deux grandeurs à l'échelle de la Note 1 en mode
  « css » (0,1° = 3,41 px) ; l'échelle de 96 ppi, moins prudente pour la surface, s'obtient en
  géométrie physique (pas de 0,264583 mm, distance de 711,7 mm ; précisé par délégation,
  révisable par le propriétaire).

### 2.3 Fréquences

- WCAG : plus de trois flashs (sept transitions) dans une période d'une seconde. Aucun seuil de
  fréquence haute : 2.3.1 ne dit rien d'un scintillement au-delà de ce que l'écran affiche.
- WCAG 1.0 interdisait tout scintillement entre 3 et 50 Hz, « even of a single pixel » ; WCAG 2
  l'a remplacé par le critère actuel (Understanding 2.3.1).
- UIT-R BT.1702-3 : plus de trois flashs (six changements) par seconde ; des flashs dont les fronts
  sont séparés d'au moins 334 ms (60 Hz) ou 360 ms (50 Hz) sont admis quelle que soit leur surface.
  Une suite conforme de plus de cinq secondes « might constitute a risk » (note 07).

### 2.4 UIT-R BT.1702-3 (télévision)

- Flash potentiellement dangereux : écart de 20 cd/m² ou plus si l'image sombre est sous
  160 cd/m² ; au-delà, contraste de Michelson de plus de 1/17 (HDR). Transition vers ou depuis un
  rouge saturé dangereuse quelle que soit la luminance.
- Surface : plus de 25 % de l'écran affiché (et non d'un champ de 10°).
- Motifs (ligne directrice 2 et pièce jointe informative) : plus de cinq paires de bandes claires et
  sombres nettement visibles ; fixes sur plus de 40 % de l'écran, ou changeant de sens, oscillant,
  flashant ou s'inversant sur plus de 25 % ; même écart de luminance qu'un flash.
- Environnement : pièce sombre, écran lumineux ou grand, vision rapprochée aggravent le risque ;
  photosensibilité plus fréquente avant 20 ans (annexe 5).
- Mesure : photomètre sur l'écran ; SDR supposé à 200 cd/m² pour le blanc dans les contrôles
  électriques, ce qui fait coïncider 20 cd/m² avec 10 % de la plage (CALCUL).

### 2.5 Scintillement de la lumière (éclairage)

- CIE TN 006:2016 : définitions (scintillement, effet stroboscopique, effet de réseau fantôme),
  profondeur de modulation, Flicker Index, Percent Flicker, flickermètre ; exclut le scintillement
  chromatique, les feux clignotants à environ 1 Hz, les seuils d'acceptabilité et les artefacts des
  systèmes de capture et de reproduction vidéo. Entre 10 et 20 Hz, un scintillement peut être perçu
  sous 0,3 % de profondeur de modulation.
- IEEE 1789-2015 : pratique recommandée sur la modulation du courant des LED ; texte non lu. Selon
  une présentation publique de ses auteurs (note 10), pourcentage de scintillement admissible =
  fréquence × 0,08 pour une fréquence de 100 Hz au moins, 10 % au plus si la fréquence est
  inconnue ; ces règles visent la lumière d'une source, pas le contenu d'une image.

### 2.6 Ce que l'équipe retient comme seuils applicables, avec leur source

| Grandeur | Valeur | Source | Calculable sur les images émises ? |
|---|---|---|---|
| Écart de luminance relative d'une transition | ≥ 0,10 | WCAG 2.2, glossaire | oui (CALCUL) |
| Luminance relative de l'image sombre | < 0,80 | WCAG 2.2, glossaire | oui |
| Flashs par seconde | ≤ 3 (sept transitions refusées) | WCAG 2.2 ; G19 | oui, si la cadence est connue |
| Surface simultanée | ≤ 25 % de tout champ de 10° | WCAG 2.2 | oui, sous HYPOTHÈSE de géométrie |
| Rouge saturé | R/(R + G + B) ≥ 0,8 et Δu'v' > 0,2 | WCAG 2.2, Note 3 ; Understanding | oui (interprétations, § 7) |
| Exception du motif fin | éléments < 0,1°, motif équilibré | WCAG 2.2, glossaire | en partie (interprétation D8) |
| Écart en luminance d'écran | ≥ 20 cd/m² sous 160 cd/m² ; Michelson > 1/17 au-delà | UIT-R BT.1702-3 | non : MESURE |
| Motifs réguliers | > 5 paires de bandes ; > 25 % ou > 40 % de l'écran | UIT-R BT.1702-3 (informatif) | non outillé |
| 2.3.2 (AAA) | aucun flash de plus de trois par seconde, toute surface | WCAG 2.2 | oui |

## 3. Ce que les critères ne couvrent pas

1. **Motifs spatiaux à haute fréquence.** WCAG exempte le bruit fin et équilibré sans le chiffrer
   (« fine », « balanced ») ; l'UIT-R ne traite que des bandes régulières. Aucune source lue ne
   donne de règle pour un bruit binaire dense dont les éléments approchent 0,1°, ni pour la gêne
   (fatigue, maux de tête) qu'un tel bruit renouvelé peut causer sans risque de crise. Les critères
   lus visent les crises photosensibles ; le confort, au sens de l'arbitrage, n'a de seuil dans
   aucun d'eux.
2. **Scintillement au-dessus de 3 Hz sur une faible surface.** Admis par 2.3.1 et par l'UIT-R sous
   25 % ; interdit par 2.3.2 sans condition de surface. Aucun critère ne chiffre la gêne d'un
   scintillement local dense et durable.
3. **Cadence réelle de l'écran et persistance.** WCAG vise le contenu : « The author has no control
   of the first two » (l'écran et l'ordinateur). La CIE et l'IEEE visent la modulation de la
   lumière d'une source et excluent la vidéo. Aucune source lue ne traite l'interaction entre la
   cadence des états du contenu, la tenue réelle (rafraîchissements manqués, fréquence variable),
   le temps de réponse des pixels, le maintien de l'image (« sample-and-hold ») et la modulation du
   rétroéclairage.
4. **Luminance absolue et environnement.** WCAG raisonne en luminance relative ; l'UIT-R en cd/m²,
   avec un blanc de référence de 200 cd/m² pour les contrôles électriques. Un téléphone ou un
   portable au maximum de luminosité dépasse souvent ce blanc de référence (HYPOTHÈSE, non mesurée
   ici) ; la pièce sombre et la vision rapprochée aggravent (UIT-R, annexe 5).
5. **Durée.** WCAG compte par seconde ; l'UIT-R signale qu'une suite conforme de plus de cinq
   secondes pourrait constituer un risque. Un transfert dure des minutes.
6. **Aperçu du récepteur.** L'application Android affiche un aperçu de la caméra
   (`apps/android/app/src/main/java/com/vorqalux/receiver/camera/Camera2Source.kt` l. 136 ; ADR 0012,
   l. 460-461). L'utilisateur regarde donc aussi, sur son téléphone, une image du signal
   rééchantillonnée par la caméra : le repliement d'un motif fin peut y produire du moiré, c'est-à-
   dire des variations de grande taille et de basse fréquence spatiale, qui ne sont plus un motif
   fin (HYPOTHÈSE, NOT RUN). Aucun critère lu ne vise ce cas.

## 4. Ce que cela implique pour nos signaux (CALCUL)

### 4.1 Paramètres réels, lus dans le code et les ADR

| Paramètre | Valeur | Source |
|---|---|---|
| Niveaux des cellules de données FF1 | codes 0 et 255 (luminance relative 0 et 1) | `crates/fast/src/ff1/mod.rs` l. 117 ; `crates/fast/src/ff1/render.rs` l. 457 |
| Tailles de cellule FF1 | 2, 3, 4, 6, 8, 12 px ; 2 px par défaut ; module M = 20 par défaut | `crates/fast/src/ff1/geometry.rs` l. 49-53 |
| Zone de données FF1 | `[10M, L − 10M) × [10M, H − 10M)` | `crates/fast/src/layout.rs` l. 144 |
| Bandeaux FF1 | 64 × 4 cellules de M px, haut et bas, noires ou blanches, réécrites à chaque état | `crates/fast/src/layout.rs` l. 133-134 ; `render.rs` l. 408-420 |
| Règles FF1 | 12 bandes verticales (code de Gray du compteur, bande et complément) à gauche et à droite | `crates/fast/src/layout.rs` l. 16 ; `render.rs` l. 421-430 |
| Tenue FF1 | 8 rafraîchissements par défaut, 6 expérimentale ; écran par défaut du chemin hors écran 3200 × 2000 à 120 Hz | `apps/desktop/src/fast_args.rs` l. 58-66 |
| Cadence FF1 sur EU-REF | 14,475 états/s (115,8 Hz, tenue 8) ; 19,3 états/s en tenue 6 | ADR 0012, l. 204-205 et l. 221 |
| P0 : niveaux | moyenne B de 0,30 ou 0,70 en lumière linéaire ; détails ± 0,055 par voie H, V, D ; sous-cellules dans [0,135 ; 0,865] | `crates/phy/src/haar.rs` l. 12-24 |
| P0 : tenues | B : 6 rafraîchissements à 60 Hz (10 états/s) ; H, V, D : 3 (20 états/s) | `apps/cli/src/inspect.rs` l. 60-66 ; `apps/cli/src/export.rs` l. 1-3 |
| P0 : géométrie | canvas 416 × 224 sous-cellules, grille 208 × 112 macro-cellules, 18 tuiles de 32 × 32 ; placement entier centré | `crates/phy/src/profile.rs` l. 37-62 ; `crates/phy/src/modulator.rs` l. 280-281 |

Pour P0, la luminance relative au sens de WCAG est, aux arrondis de 8 bits près, la valeur linéaire
du code (CALCUL : 0,30 donne le code 149, soit 0,3005 ; 0,70 donne 218, soit 0,7011). Les
sous-cellules prennent les valeurs 0,135, 0,245, 0,355, 0,465 (moyenne 0,30) et 0,535, 0,645, 0,755,
0,865 (moyenne 0,70) ; seule 0,865 dépasse 0,80.

### 4.2 FF1 sur l'émetteur de référence (EU-REF, 3200 × 2000, 115,8 Hz)

- Zone de données : 2800 × 1600 px, 70 % de l'écran ; 1 120 000 cellules de 2 px (CALCUL ; même
  nombre que l'ADR 0012, l. 99).
- Chaque basculement de cellule est une transition de luminance relative de 1,0 dont l'image sombre
  vaut 0 : c'est une transition de flash général au sens de WCAG (CALCUL).
- HYPOTHÈSE : bits brouillés équiprobables et indépendants d'un état à l'autre. Alors chaque cellule
  bascule avec une probabilité 1/2 à chaque changement d'état, soit 7,24 transitions par seconde en
  moyenne à 14,475 états/s. Une fenêtre de moins d'une seconde contient 14 ou 15 changements ; la
  probabilité qu'une cellule y fasse au moins sept transitions est de 0,60 ou 0,70 (CALCUL,
  loi binomiale). La plupart des cellules dépassent donc trois flashs par seconde au cours d'une
  émission : 2.3.2 (AAA) est dépassé par construction.
- Surface simultanée : à chaque changement d'état, environ la moitié des cellules d'un champ de 10°
  basculent ensemble. Pour tout champ dont la zone de données couvre plus de la moitié, la part
  simultanée dépasse 25 % à chaque état, 14 ou 15 fois par seconde : **sans l'exception du motif
  fin, le seuil du flash général de 2.3.1 est dépassé** (CALCUL). La SIMULATION s01 (0,509 de
  surface simultanée, 15 transitions de champ en moins d'une seconde) ne confirme que la fraction
  d'environ 0,5, qui ne dépend pas de la géométrie ; elle est faite en 1280 × 720 sur un écran
  supposé de 15,6 pouces et ne dit rien de la géométrie d'EU-REF.
- Ce dépassement ne disparaît que si l'exception du motif fin s'applique (§ 4.3).
- Bandeaux : 1280 × 80 px à M = 20. Un champ de 10° à 60 cm sur un pas de 0,094 mm (HYPOTHÈSE de
  géométrie, § 4.3) mesure 1111 × 834 px ; un bandeau y occupe au plus 1111 × 80 px, 9,6 % du
  champ, et seule une partie de ses cellules change : sous 25 % (CALCUL). Ses cellules de 20 px
  (1,9 mm) dépassent 0,1° en deçà de 1,08 m (CALCUL).
- Règles : 12 bandes, soit six paires claires et sombres, au-delà des « more than five light and
  dark pairs » de la pièce jointe informative de l'UIT-R ; mais la surface des deux règles (chacune
  de 8M × (H − 20M), soit 160 × 1600 px) est de 8 % de l'écran, sous les 25 % et 40 % de ce texte,
  rapportés à l'écran entier (CALCUL). À vérifier sur le rendu réel (NOT RUN).

### 4.3 Exception du motif fin : dépendance à l'écran et à la distance

Distance en deçà de laquelle une cellule de c px dépasse 0,1° : d = c × pas / tan(0,1°)
(CALCUL ; tan(0,1°) = 0,0017453). Le pas de l'écran d'EU-REF n'est pas écrit dans le dépôt :
les pas ci-dessous sont des HYPOTHÈSES (diagonales supposées).

| Écran supposé (HYPOTHÈSE) | Pas | 2 px | 4 px | 8 px | 12 px |
|---|---|---|---|---|---|
| 3200 × 2000 de 14 pouces | 0,0942 mm | 108 mm | 216 mm | 432 mm | 648 mm |
| 1920 × 1080 de 15,6 pouces (fenêtre de 1280 × 720 px physiques, complément du 2026-12-06) | 0,1799 mm | 206 mm | 412 mm | 824 mm | 1237 mm |
| 1920 × 1080 de 21,5 pouces | 0,2479 mm | 284 mm | 568 mm | 1136 mm | 1704 mm |

Lecture :

- Les cellules de 2 px de FF1 restent sous 0,1° à toute distance de vision habituelle sur ces
  écrans ; si l'on admet que le bruit binaire est « fine, balanced » au sens du glossaire, le
  dépassement de 2.3.1 tombe pour elles (interprétation D8, § 7).
- Les types robustes à grosses cellules (`c8:0`, `c4:*`, candidats du profil universel, ADR 0015,
  tableau des candidats) sortent de l'exception dès que l'observateur est plus près que la distance
  du tableau : 43 cm à 1,14 m pour 8 px. Sur un écran moins dense, ou dans une fenêtre de
  navigateur zoomée, ou sur un vidéoprojecteur vu de près, la distance grandit encore.
- Le complément du 2026-12-06 définit l'émetteur minimal par sa surface physique effective
  d'émission et ses caractéristiques optiques, et qualifie séparément chaque configuration : la
  même logique s'impose ici. Le pas réel et la distance minimale plausible font partie de la fiche
  de chaque configuration (précisé par délégation, révisable par le propriétaire).
- Tension relevée, sans conclusion : la robustesse pour les récepteurs faibles demande des cellules
  grosses à l'écran ; l'exception du motif fin demande des cellules petites à l'œil. Les deux
  grandeurs sont angulaires, vues l'une de la caméra, l'autre de l'observateur.

### 4.4 Émetteur minimal à 60 Hz et types robustes

- À 60 Hz, la tenue 8 de FF1 (`fast_args.rs` l. 58) donne 7,5 états/s. Une fenêtre de moins d'une
  seconde contient jusqu'à 8 changements d'état ; pour un motif qui n'est pas fin, la surface
  simultanée dépasse 25 % à chaque changement, donc au moins sept transitions de champ en moins
  d'une seconde : dépassement (CALCUL ; SIMULATION s08 : 8 transitions de champ, dépassement).
- Résultat structurel de la lecture (CALCUL, sous la lecture D5 de la surface simultanée) : un motif
  non fin dont chaque changement d'état bouleverse plus de 25 % d'un champ de 10° ne passe le seuil
  de 2.3.1 que si aucune fenêtre de moins d'une seconde ne contient sept changements, c'est-à-dire
  à moins de 6 états/s avec une marge, ou à exactement 6 états/s sous la convention D3 de l'outil
  (fenêtre semi-ouverte : la septième transition, à 1,000 s exactement, n'est pas comptée ; TEST
  `test_frontiere_d3_six_etats_par_seconde`) ; ou si chaque changement touche au plus 25 % de tout
  champ. La technique G19 ne fixe pas de convention de bord, et la cadence réelle de l'écran n'est
  pas exacte : à 59,94 Hz, une tenue de 10 donne 5,994 états/s, mais une fréquence réelle un peu
  au-dessus de 60 Hz ou des tenues irrégulières font tomber la septième transition sous 1 s.
  Frontière sensible à la cadence réelle (MESURE NOT RUN). Ce n'est pas une décision ; c'est une
  conséquence des définitions, à confronter à un avis compétent.
- Le programme FF1-H mêle des états de types différents ; tous sont binaires et brouillés, donc
  chaque changement d'état bascule environ la moitié des cellules quel que soit le type. Mêler un
  type rapide fin et un type robuste grossier ne réduit pas la cadence des transitions (CALCUL) ;
  les états du type robuste portent le grain grossier. Une statistique de grain globale masque ce
  mélange : avec un cycle c2, c8, c8, c8, c8, le grain médian global vaut 4 px (SIMULATION s09),
  sous le côté de 0,1° de 4,85 px supposé, alors que les transitions entre états c8 sont
  grossières. L'outil 1.1.0 juge l'exception à chaque rafraîchissement : s09 dépasse le seuil
  (12 transitions de champ non exemptées en moins d'une seconde), où l'outil 1.0.0 accordait
  l'exception (§ 8.3).

### 4.5 P0 (profil expérimental historique)

- Sur EU-REF, facteur entier 7 (CALCUL : min(3200 / 416, 2000 / 224) arrondi par défaut) : sous-cellule
  de 7 px, macro-cellule de 14 px ; les 18 tuiles couvrent 2688 × 1344 px, 56 % de l'écran.
- Voie B : changement de 0,40 de la moyenne d'une macro-cellule quand son bit change, à 10 états/s.
  Voies de détail : chaque bit qui change déplace une sous-cellule de 0,11, au-delà du seuil de
  0,10, à 20 états/s. Toutes ces transitions ont une image sombre sous 0,80 sauf la valeur 0,865.
- Grain : 14 px (B) ou 7 px (détails), soit 1,32 mm et 0,66 mm sur un pas de 0,094 mm, au-dessus
  de 0,1° en deçà de 75 cm et 38 cm (CALCUL sous la même HYPOTHÈSE de pas). Avec des bits
  équiprobables, la surface simultanée d'un champ dans les tuiles dépasse 25 % à chaque état B :
  dépassement de 2.3.1 sans exception à vision rapprochée (CALCUL). P0 a été émis et filmé
  (ADR 0015, tableau des candidats) : ce calcul ne dit rien de ce qui a été ressenti alors, qui n'a
  pas été relevé.

### 4.6 Ce qui serait un dépassement au sens des critères, et ce qui ne peut pas être jugé

Serait un dépassement de 2.3.1, au sens des définitions lues, si la géométrie est celle supposée :
tout signal dont, dans un champ de 10° à la distance de vision la plus courte, plus de 25 % de la
surface fait des transitions d'au moins 0,10 sept fois en moins d'une seconde, sans être un motif
fin (éléments sous 0,1°) et équilibré. Les signaux binaires denses du dépôt sont dans ce cas dès que
leurs cellules dépassent 0,1° ; ils dépassent tous 2.3.2 (AAA).

Ne peut pas être jugé sans mesure :

- la luminance réelle des niveaux affichés (seuils de l'UIT-R en cd/m², contraste de Michelson) ;
- le pas réel, la surface effective d'émission et la distance de vision des configurations ;
- la cadence réellement tenue (rafraîchissements manqués, fréquence variable), le temps de réponse,
  la modulation du rétroéclairage ;
- les motifs réguliers des rendus réels (pilotes au pas fixe, règles, anneaux des tuiles de P0) ;
- l'aperçu caméra sur le téléphone récepteur ;
- la gêne, qui n'a pas de seuil dans les sources lues.

## 5. Pourquoi une luminance globale constante ne suffit pas, et ce qu'il faut mesurer en plus

Raisons tirées des textes :

1. La surface qui compte est celle des flashs simultanés dans un champ de 10°, « adding up the
   contiguous area that is flashing simultaneously » (Understanding 2.3.1). Une zone qui s'éclaircit
   pendant que sa voisine s'assombrit fait deux flashs, pas zéro.
2. L'exception du damier n'aurait pas d'objet si des changements opposés se compensaient : un damier
   qui s'inverse garde sa luminance moyenne, et le glossaire ne l'exempte que si ses cases mesurent
   moins de 0,1°. Un damier à grandes cases est donc un dépassement malgré une moyenne constante.
3. L'UIT-R vise expressément les motifs qui « reverse in contrast » (ligne directrice 2).
4. G176 justifie le champ de 10° par la vision centrale ; ce qui y flashe compte localement.

Démonstrations (TEST, sorties archivées) :

- t07, damier de cases de 32 px inversé 15 fois par seconde : luminance globale crête à crête 0,0,
  moyennes des 64 zones crête à crête 0,0 ; 100 % des pixels changent à chaque inversion ; surface
  simultanée 1,0 ; 15 transitions de champ en moins d'une seconde ; dépassement.
- t08, même damier en cases de 2 px : mêmes valeurs globales et locales ; exception applicable
  (cases de 2 px < 3,41 px, toutes les transitions exemptées) ; pas de dépassement de 2.3.1,
  dépassement de 2.3.2.
- t09, même damier en cases de 4 px : pas d'exception (4 px ≥ 3,41 px), dépassement.
- t10, damier de 32 px sur la moitié gauche, de 2 px sur la moitié droite : luminance globale
  constante ; la moitié fine est exemptée, la moitié grossière dépasse (15 transitions de champ).
- s01, séquence binaire dense de cellules de 2 px (SIMULATION) : luminance globale crête à crête
  0,0041 pour une moyenne de 0,408, soit une profondeur de modulation (max − min) / (max + min)
  d'environ 0,5 % (CALCUL) ; part de surface simultanée 0,509.

Il faut donc mesurer, en plus de la luminance globale : la surface simultanée par champ de 10° et
le nombre de ses transitions par seconde ; le grain du motif rapporté à 0,1° à la distance la plus
courte ; l'équilibre à l'échelle du champ ; le rouge saturé ; la cadence et les tenues réelles ;
la luminance absolue des niveaux ; le comportement temporel de l'écran ; les motifs réguliers ;
l'aperçu caméra. La CIE indique enfin qu'entre 10 et 20 Hz un scintillement peut être perçu pour
une profondeur de modulation de moins de 0,3 % (CIE TN 006, § 4.2.3). La moyenne d'image de s01
varie avec une profondeur d'environ 0,5 % (CALCUL ci-dessus). La comparaison n'est qu'un ordre de
grandeur : la CIE vise la modulation périodique de la lumière d'une source d'éclairage, pas la
moyenne d'un écran dont les états sont tirés au hasard. Elle suffit à dire qu'une luminance globale
« presque » constante n'est pas, à elle seule, une absence de scintillement perceptible ; seule une
mesure de l'écran le dirait.

## 6. Démonstrations Web (arbitrage § 5)

EXIGENCE FERME : « Les démonstrations Web doivent nécessiter une action volontaire avant le
démarrage du signal optique et proposer un arrêt immédiatement accessible. »

Ce que les textes lus ajoutent :

- L'arrêt ne rend pas un flash admissible : « turning the flash off is also not an option since the
  seizure could occur faster than most users could turn it off » (Understanding 2.3.1).
- L'avertissement ne suffit pas : « Warnings can be provided but people may miss them and children
  may not be able to read or understand them » (G15).
- Non-interférence (WCAG 2.2, § 5.2.5) : 2.3.1 s'applique à tout le contenu de la page. Une page qui
  afficherait un signal dépassant les seuils ne pourrait pas figurer dans une déclaration de
  conformité WCAG, quel que soit le bouton de démarrage (lecture du texte, CALCUL).
- 2.2.2 (Pause, Stop, Hide) exige un moyen de pause, d'arrêt ou de masquage pour une information
  en mouvement, clignotante ou défilante qui, à la fois, (1) démarre automatiquement, (2) dure plus
  de cinq secondes et (3) est présentée en parallèle d'autres contenus (note 01). Un signal plein
  écran seul, démarré par un geste volontaire, n'est donc pas forcément visé par 2.2.2 ; l'arrêt
  reste exigé de toute façon par l'arbitrage § 5.

L'action volontaire et l'arrêt sont donc nécessaires et non suffisants : ils ne remplacent pas
l'évaluation des seuils.

État du dépôt : aucun émetteur Web (ADR 0015, § U3, ligne EU-N : NOT RUN). L'émetteur de bureau P0
demande de cocher un avertissement de scintillement avant d'activer « Démarrer » et s'arrête par
Échap (`research/reports/M3_desktop.md` l. 166-169 ; `apps/desktop/src/app.rs` l. 717) ; la fenêtre FF1
s'arrête par Échap ou fermeture (`apps/desktop/src/fast_window.rs` l. 466-467) ; l'application
Android affiche un avertissement de scintillement au premier scan (`research/reports/M3_android.md`
l. 86).

**Résultat négatif connu du dépôt : l'arrêt immédiat n'est pas démontré sur l'émetteur de
bureau.** Une fenêtre de diffusion qui ne se ferme pas a été signalée le 2026-12-02 ; la fenêtre,
la version et la cause ne sont pas établies, et aucun essai automatique ne la couvre
(`research/MATRIX.md`, § 2, ligne Q36, et § 6, « Problèmes ouverts » ; ADR 0009, « Conséquences »,
point ouvert daté du 2026-12-02). Le risque décrit par ces sources : Échap et la fermeture de la
fenêtre n'envoient qu'une commande d'arrêt (`Command::Stop`), que le fil de rendu ne lit qu'entre
deux itérations ; un fil bloqué dans un appel du pilote n'appelle jamais la fin de diffusion, et la
fenêtre plein écran « toujours au premier plan » n'est jamais détruite ; à la sortie, l'attente de
ce fil n'a pas de délai maximal (MATRIX.md, § 6, et ADR 0009, qui citent les lignes de
`apps/desktop/src/app.rs` et `apps/desktop/src/broadcast.rs`). Les deux essais physiques de Q36 se
sont, eux, terminés avec un bilan. Conséquence pour toute démonstration (précisée par délégation,
révisable par le propriétaire) : un arrêt qui ne dépend pas du fil de rendu (retrait immédiat de
l'image ou de la fenêtre par le fil de l'interface, sans attendre le rendu), une attente bornée du
fil de rendu, et un essai qui provoque un rendu bloqué et vérifie que l'image disparaît dans un
délai écrit d'avance. Tant que cet essai n'est pas fait, l'exigence « arrêt immédiatement
accessible » de l'arbitrage § 5 n'est pas tenue pour satisfaite par l'émetteur de bureau.

Propositions pour une future démonstration Web (précisées par délégation, révisables par le
propriétaire ; aucune n'est décidée) : démarrage par un geste explicite, jamais à l'ouverture de la
page ; arrêt par toute touche, tout clic ou contact et par Échap, et arrêt automatique quand la page
perd le premier plan ; surface d'émission bornée et taille angulaire des cellules rapportée à une
distance minimale annoncée ; avertissement visible avant le démarrage, sans le tenir pour une
protection ; affichage de la caractérisation (outil de ce rapport) de la séquence montrée.

## 7. L'outil (REC-CONF-02)

`research/tools/confort_visuel/caracteriser.py` (NumPy ; OpenCV pour la seule lecture des PNG). Entrées :
dossier de PNG numérotés, `.npy`, ou fichier brut d'images de luminance 8 bits concaténées
(`--dims LxH`, format de `states.raw` du chemin hors écran de FF1). Cadence obligatoire (`--hz`) ;
`--tenue H` ou `--etats-par-seconde R` pour des états ; géométrie de référence, CSS ou physique
(`--pas-mm` ou `--largeur-mm`, `--distance-mm`) ; pas de balayage des positions du champ
(`--pas-champ`, 1 px par défaut). Sorties : JSON trié et arrondi à six décimales, sans date ni
chemin ; texte lisible. Mode d'emploi : `research/tools/confort_visuel/README.md`. Version 1.1.0.

Grandeurs et définitions (table `DEFINITIONS` du code, recopiée dans chaque JSON) :

| Clé | Grandeur | Statut |
|---|---|---|
| D1 | Luminance relative WCAG 2.2 | texte de la source |
| D2 | Transition significative par pixel : hystérésis de 0,10 autour du dernier extrême, image sombre < 0,80, datée à sa confirmation | APPROXIMATION de « adjacent peaks and valleys » |
| D3 | Plus de trois flashs : sept transitions en moins d'une seconde | texte (G19) |
| D4 | Champ de 10° : 4:3 de 10° × 7,5° ; mode « css » à l'échelle de la Note 1 (champ de 341 × 256 px, 0,1° = 3,41 px) ; toutes les positions au pas de 1 px (défaut), ou pas s avec borne de sous-estimation publiée | texte (G176, Note 1) ; arrondi au pixel APPROXIMATION ; choix de l'échelle « css » précisé par délégation |
| D5 | Surface simultanée : part du champ dont les pixels font une transition au même rafraîchissement, quel qu'en soit le sens, pour chaque position | INTERPRÉTATION (appuyée sur l'exception du damier) ; sous-estimation possible par le seul arrondi des dimensions du champ (et par le pas s'il dépasse 1 px, borne publiée) ; surestimation possible, l'opposition des transitions successives n'étant pas vérifiée |
| D6 | Seuil du flash général : un champ compte sept transitions de champ en moins d'une seconde | composition de D3 et D5 |
| D7 | Rouge saturé : R/(R + G + B) ≥ 0,8 sur composantes linéarisées ; noir = chromaticité du blanc D65 ; pas d'exception de motif fin | INTERPRÉTATIONS ; faux positif connu sur les rouges très sombres (ci-dessous) |
| D8 | Exception du motif fin, jugée pour chaque pixel en transition et à chaque rafraîchissement, dans une fenêtre d'environ 1° autour de lui : « fin » = moins de la moitié des plages de transitions de même sens (en lignes, et séparément en colonnes) mesurent 0,1° ou plus ; « équilibré » = la moyenne de la fenêtre ne fait pas elle-même de transition ; surface après exception comptée champ par champ | INTERPRÉTATION (précisée par délégation, révisable par le propriétaire) |
| D9 | 2.3.2 par pixel | texte ; amplitude 0,10 reprise de D2 |
| D10, D11 | Luminance globale ; moyennes par zones | CALCUL |
| D12 | Stabilité des valeurs émises (pente, écart type de la moyenne et de l'écart type spatial) | CALCUL ; écran physique NOT RUN |
| D13 | Spectre temporel moyen de pixels tirés au hasard ; parts sous 3 Hz, de 3 à 30 Hz, au-delà | repères de lecture |
| D14 | Cadence : tenues observées ; persistance par filtre du premier ordre (`--reponse-ms`) | SIMULATION pour la persistance |
| D15 | Grandeurs d'origine de CU-12 (a) de l'ADR 0015 | CALCUL |
| D16 | Résidu à l'échelle de 0,1° (moyennes par blocs) | aide à l'interprétation, ne décide rien |

Chaque sortie porte six verdicts : seuil général dépassé sans l'exception ; exception applicable ;
seuil général dépassé (après exception) ; seuil rouge dépassé ; plus de trois flashs par seconde
quelque part (2.3.2) ; dépassement par la seule luminance globale. Ce sont des lectures outillées
des définitions, pas des qualifications. Le JSON donne aussi, sans puis avec l'exception, la part
simultanée maximale et la position du champ où elle est atteinte, et le premier champ, dans
l'ordre de balayage, qui atteint le plus grand nombre de transitions de champ en moins d'une
seconde.

Choix et limites connus :

- D5 : la part simultanée est calculée pour toutes les positions du champ (image intégrale, pas
  de 1 px). Elle ne peut être sous-estimée que par l'arrondi des dimensions du champ au pixel et,
  si l'on choisit `--pas-champ s` avec s > 1, d'au plus (s − 1) × (largeur + hauteur) /
  (largeur × hauteur), borne écrite dans le JSON. D5 ne vérifie pas que les transitions
  successives d'un champ sont opposées : sur ce point, elle peut compter plus de transitions de
  champ qu'une lecture stricte, jamais moins. La version 1.0.0 balayait les positions au quart du
  champ et pouvait manquer la position la plus défavorable (faux négatif, § 8.3).
- D8 est jugée localement. La version 1.0.0 décidait l'exception une fois pour toute la séquence,
  sur un grain médian global : une zone grossière voisine d'un motif fin, ou des états grossiers
  mêlés dans le temps à des états fins, étaient exemptés avec lui (faux négatifs, § 8.3). Limite
  connue de la version 1.1.0 : du côté grossier d'une frontière avec un motif fin, une bande d'au
  plus r pixels (r = demi-côté de la fenêtre locale, 17 px en géométrie « css ») peut être
  exemptée ; l'essai t10 la laisse sans effet sur le verdict, une zone grossière plus étroite que
  le champ pourrait en souffrir (non évalué).
- D7, faux positif connu : la convention qui donne au noir la chromaticité du blanc D65 fait
  compter comme flash rouge une alternance entre le noir et un rouge très sombre (TEST t12 : rouge
  de code 20, luminance relative 0,0015, déclaré « seuil rouge dépassé »). La définition de
  travail de WCAG 2.0 (Note 3 des seuils, relue le 2026-12-06, note 12) exigeait en plus une
  variation de (R − G − B) × 320 supérieure à 20, c'est-à-dire R linéaire > 0,0625 contre le noir,
  soit un code rouge de 71 ou plus quand G = B = 0 (CALCUL, vérifié par l'essai
  `test_rouge_tres_sombre_faux_positif_documente`). Sur un rendu réel (anticrénelage, bruit de
  faible niveau), la convention actuelle peut donc donner des faux positifs ; elle est gardée parce
  qu'elle est conservatrice, et le choix est révisable par le propriétaire.
- D8 n'emploie pas le résidu à 0,1° (D16) comme critère : un bruit binaire de cellules de 2 px
  moyenné par blocs de 4 px garde des variations de bloc jusqu'à 1,0 (s01 : 66 % des blocs à plus
  de trois flashs par seconde), alors que le glossaire exempte nommément le bruit blanc fin. Le
  résidu reste publié pour l'avis compétent.
- La moyenne spatiale se fait en lumière linéaire. La Note 4 de la luminance relative demande, pour
  un tramage à la source, la moyenne des composantes R, G, B codées : les deux lectures diffèrent
  (pour un mélange égal de noir et de blanc, 0,5 contre 0,21) ; seule D16 est concernée.
- L'outil n'évalue pas les motifs réguliers de l'UIT-R ni aucune grandeur en cd/m².
- Aucune comparaison avec un analyseur reconnu (Harding FPA, PEAT) : NOT RUN.

## 8. Essais et résultats (TEST, SIMULATION)

### 8.1 Essais automatiques (TEST)

Commande (racine du dépôt) :

```
python -E -P -B -X utf8 -m unittest discover -s research/tools/confort_visuel -p "test_*.py" -v
```

Résultat : 28 essais, 28 réussis, code de sortie 0 (`research/reports/data/confort_visuel/essais.txt`).
Ils couvrent : luminance relative de valeurs connues ; aplat ; alternances plein écran à 5 Hz
(dépassement), 3 Hz (pas de dépassement, six transitions) et 3,33 Hz (sept transitions en 0,9 s,
dépassement) ; surfaces de 150 × 120 px (18 000 px, sous 21 824) et 160 × 140 px (22 400 px,
au-dessus) ; écart de 0,046 (aucune transition) et paire 235 / 255 (image sombre à 0,83, pas un
flash) ; rouge et noir, rouge et gris de même luminance (flash rouge sans flash général), rouge à
2 Hz ; damiers de 32 px et de 2 px ; damier de 2 px vu de si près que 0,1° < 2 px ; binaire dense de
2 et 8 px ; cadence non entière (20 états/s à 50 Hz : tenues de 2 et 3) ; tenue constante ;
présentation répétée identique à la tenue ; persistance ; lecture PNG, `.npy` et brut identique ;
deux exécutions identiques octet pour octet ; erreurs d'usage. Ajoutés après la relecture adverse
(classe `Correctifs`, attentes écrites avant l'exécution de la version 1.1.0) : damier de 4 px en
géométrie « css » (pas d'exception) ; zone grossière de 32 px à côté d'un damier de 2 px, coupure
à 512 et à 400 px (dépassement venu de la zone grossière) ; programme mêlé dans le temps (cycle
c2, c8, c8, c8, c8 : dépassement) ; deux blocs placés à 0 et à 42 px d'une position de balayage
au quart du champ (part de 23 040 / 87 296 = 0,2639 trouvée dans les deux cas ; au pas de 85 px, la
part trouvée plus la borne publiée couvre 0,2639) ; rouge très sombre (faux positif documenté) ;
frontière de la convention D3 (tenue 10 à 60 Hz : six transitions, pas de dépassement ; tenue 9 :
dépassement).

Deux attentes ont été réécrites, et le sont ici en clair. (1) Le résidu D16 du damier de 2 px
valait 0 en version 1.0.0 (blocs de 4 px) ; en 1.1.0, le côté de 0,1° en géométrie « css » est de
3,41 px, les blocs mesurent 3 px, et la première exécution a donné 0,111111 : la valeur 1/9 (un
bloc de 3 × 3 passe de 4 à 5 pixels blancs sur 9) est expliquée par le calcul, et l'attente a été
écrite APRÈS cette exécution. (2) La première version du générateur des deux blocs les plaçait
trop loin l'un de l'autre (erreur de construction de la séquence) ; corrigée, l'attente de 0,2639
est restée la même.

Contrôle de sensibilité des essais (TEST, archivé) :

```
python -E -P -B -X utf8 research/tools/confort_visuel/controle_sensibilite.py > research/reports/data/confort_visuel/sensibilite.txt
```

Chaque constante de seuil est faussée à son tour (part de 25 % portée à 50 % ; sept transitions
portées à huit ; 0,80 porté à 0,90 ; écart de 0,10 porté à 0,25 ; écart u'v' de 0,2 porté à 0,3 ;
demi-côté de la fenêtre locale de D8 porté de 5 à 0 côtés de 0,1°). L'essai attendu en échec pour
chacune était écrit dans le script avant l'exécution ; il échoue à chaque fois, avec d'autres
(journal `sensibilite.txt` : 4, 2, 1, 1, 3 et 2 échecs sur 28 ; aucun sans mutation ; code de
sortie 0).

### 8.2 Cas archivés

Commande :

```
python -E -P -B -X utf8 research/tools/confort_visuel/generer_archives.py --sortie research/reports/data/confort_visuel/sorties
```

Exécutée deux fois le 2026-12-06 avec la version 1.1.0, la seconde vers un dossier temporaire :
44 fichiers identiques octet pour octet (`research/reports/data/confort_visuel/README.md`). Commande
exacte de chaque cas et empreinte de sa séquence : `sorties/commandes.txt` ; tableau complet :
`sorties/resume.txt`.

Cas d'essai (TEST, géométrie « css » à l'échelle de la Note 1 : champ de 341 × 256 px, 0,1° =
3,41 px, fenêtre locale de D8 de 35 px, toutes les positions de champ examinées, 60 Hz). « Après
exception » : transitions de champ comptées sur les seuls pixels non exemptés (D8).

| Cas | Surface simultanée max | Transitions de champ max sur 1 s | Après exception | Part des transitions exemptées | Seuil général | Exception | Rouge | 2.3.2 | Globale seule |
|---|---|---|---|---|---|---|---|---|---|
| t01 aplat | 0 | 0 | 0 | 0 | non | non | non | non | non |
| t02 alternance plein écran 5 Hz | 1,0 | 10 | 10 | 0 | **oui** | non | non | oui | oui |
| t03 alternance plein écran 3 Hz | 1,0 | 6 | 6 | 0 | non | non | non | non | non |
| t04 alternance 5 Hz, 150 × 120 px | 0,206 | 0 | 0 | 0 | non | non | non | oui | non |
| t05 rouge saturé et noir, 5 Hz | 1,0 | 10 | 10 | 0 | **oui** | non | **oui** | oui | oui |
| t06 rouge saturé et gris de même luminance, 5 Hz | 0 | 0 | 0 | 0 | non | non | **oui** | non | non |
| t07 damier 32 px inversé, 15 Hz | 1,0 | 15 | 15 | 0 | **oui** | non | non | oui | non |
| t08 damier 2 px inversé, 15 Hz | 1,0 | 15 | 0 | 1,0 | non | **oui** | non | oui | non |
| t09 damier 4 px inversé, 15 Hz | 1,0 | 15 | 15 | 0 | **oui** | non | non | oui | non |
| t10 damier 32 px (moitié gauche) et 2 px (moitié droite), 1024 × 384, 15 Hz | 1,0 | 15 | 15 | 0,494 | **oui** | non | non | oui | non |
| t11 deux blocs de 90 × 128 px décalés de 42 px, 1024 × 384, 5 Hz | 0,264 | 10 | 10 | 0 | **oui** | non | non | oui | non |
| t12 rouge de code 20 et noir, 5 Hz | 0 | 0 | 0 | 0 | non | non | **oui** (faux positif documenté, § 7) | non | non |

Cas de SIMULATION, « représentatifs par construction, pas un rendu du profil réel » : fenêtre de
1280 × 720 px, fond gris, quatre carrés fixes, zone de données de 1112 × 552 px en cellules
binaires tirées au hasard ; écran supposé de 15,6 pouces en 1920 × 1080 (pas de 0,17987 mm,
HYPOTHÈSE) ; à 500 mm, champ de 485 × 364 px, 284 172 positions examinées, fenêtre locale de
49 px :

| Cas | Écran, états | Distance | 0,1° (px) | Surface simultanée max | Seuil sans exception | Part des transitions exemptées | Après exception : surface max ; transitions max sur 1 s | Seuil général | Part des pixels au-delà de 3 flashs/s (2.3.2) |
|---|---|---|---|---|---|---|---|---|---|
| s01 cellules de 2 px | 120 Hz, tenue 8 (15 états/s) | 500 mm | 4,85 | 0,509 | oui | 0,995 | 0,011 ; 0 | non | 0,637 |
| s02 cellules de 4 px | idem | 500 mm | 4,85 | 0,515 | oui | 0,850 | 0,111 ; 0 | non | 0,636 |
| s03 cellules de 8 px | idem | 500 mm | 4,85 | 0,537 | oui | 0 | 0,537 ; 15 | **oui** | 0,638 |
| s04 cellules de 4 px | idem | 300 mm | 2,91 | 0,531 | oui | 0 | 0,531 ; 15 | **oui** | 0,636 |
| s05 cellules de 2 px | 60 Hz, tenue 4 (15 états/s) | 500 mm | 4,85 | 0,509 | oui | 0,995 | 0,011 ; 0 | non | 0,637 |
| s06 cellules de 2 px | 50 Hz, 20 états/s (tenues 2 et 3) | 500 mm | 4,85 | 0,511 | oui | 0,995 | 0,010 ; 0 | non | 0,666 |
| s07 comme s01, persistance de 8 ms | 120 Hz, tenue 8 | 500 mm | 4,85 | 0,509 | oui | 1,000 | 0,002 ; 0 | non | 0,637 |
| s08 cellules de 8 px | 60 Hz, tenue 8 (7,5 états/s) | référence 1024 × 768 | 4,26 | 0,544 | oui | 0 | 0,544 ; 8 | **oui** | 0,022 |
| s09 cycle c2, c8, c8, c8, c8 | 60 Hz, tenue 3 (20 états/s) | 500 mm | 4,85 | 0,530 | oui | 0,292 | 0,530 ; 12 | **oui** | 0,666 |

Lecture (SIMULATION) :

- Dans tous les cas denses, la luminance globale varie de 0,3 % à 1,5 % crête à crête et ne fait
  aucune transition ; la surface simultanée vaut environ la moitié du champ ; pour un seul type de
  cellule, le verdict ne dépend que du grain rapporté à 0,1° (s02 contre s04 : même séquence,
  autre distance).
- s02 : des cellules de 4 px pour un côté de 0,1° de 4,85 px ne sont exemptées qu'à 85 % ; la
  surface non exemptée atteint 0,111 d'un champ, sous 25 %. La marge se réduit quand la cellule
  approche 0,1°.
- s09 : le mélange dans le temps ne protège pas les états grossiers ; les 12 transitions par
  seconde entre états c8 suffisent au dépassement.
- s08 : à 7,5 états/s, 8 transitions de champ en moins d'une seconde suffisent au dépassement ;
  2.3.2 n'est dépassé que par 2,2 % des pixels sur 3 s (huit changements au plus par fenêtre).
- s06 : la cadence non entière donne des tenues de 2 et 3 rafraîchissements et 20 transitions de
  champ en moins d'une seconde.
- s07 : avec une persistance modélisée de 8 ms à 120 Hz et une tenue de 8, les grandeurs ne
  changent presque pas ; le modèle n'est pas une mesure de dalle.
- La fréquence dominante du spectre d'un bruit tiré au hasard n'a pas de sens physique (définition
  D13) ; les parts par bande se lisent : pour s01, 35 % de la puissance de la luminance d'un pixel
  sous 3 Hz, 61 % de 3 à 30 Hz.

Ces résultats valent pour des séquences construites ; ils ne disent rien des rendus réels.

### 8.3 Résultat négatif conservé : faux négatifs de l'outil 1.0.0 (TEST, SIMULATION)

La version 1.0.0 est archivée telle quelle
(`research/reports/data/confort_visuel/outil_1_0_0/caracteriser_1_0_0.py`, SHA-256
`0c5398055ed627a7b11c2386bda8c6f9f5d6dbc8156eb19243427dc1df2a807e`) et rejouée sur les cas ajoutés :

```
python -E -P -B -X utf8 research/tools/confort_visuel/rejouer_1_0_0.py > research/reports/data/confort_visuel/outil_1_0_0/faux_negatifs.txt
```

| Cas | Version 1.0.0 | Version 1.1.0 | Cause en 1.0.0 |
|---|---|---|---|
| t09 damier 4 px | exception accordée, pas de dépassement | dépassement | côté de 0,1° pris à 4,69 px (pixel CSS) avec un champ à l'échelle de la Note 1 |
| t10 zone grossière à côté d'un motif fin | exception accordée (grain médian global 2 px), pas de dépassement | dépassement | exception décidée pour toute la séquence |
| t11 deux blocs décalés de 42 px | part trouvée 0,202, pas de dépassement | part 0,264, dépassement | positions balayées au quart du champ |
| s09 programme mêlé c2, c8 | exception accordée (grain médian global 4 px < 4,85 px), pas de dépassement | dépassement | grain médian global sur toute la séquence |
| t12 rouge de code 20 et noir | seuil rouge dépassé | seuil rouge dépassé | convention D7 inchangée (faux positif documenté) |

Ces faux négatifs ont été trouvés par la relecture adverse du 2026-12-06. La version 1.0.0 n'a
servi qu'à la première rédaction de ce rapport ; toutes ses conclusions sont reprises ici avec la
version 1.1.0.

## 9. Application aux séquences réellement émises et mesure physique (NOT RUN)

Rien de ce qui suit n'a été exécuté (règle du lot : aucun binaire du dossier de compilation n'est
lancé pendant qu'un autre lot les reconstruit).

Sorties de l'émetteur, vérifiées dans le code :

- **FF1 et FF1-H, rendu hors écran** : `vorqalux-tx send FICHIER --profile fast --offscreen DOSSIER
  [--screen LxH] [--hz F] [--store hashes|raw]` (`apps/desktop/src/main.rs` l. 26-31). Avec
  `--store raw`, `states.raw` contient les images de luminance concaténées, L × H octets par état,
  R = V = B (`apps/desktop/src/fast_offscreen.rs` l. 9-14) ; `states.jsonl` décrit chaque état, y
  compris le type d'un programme FF1-H (même fichier, l. 25-28). Une image par ÉTAT : l'outil la
  fait tenir par `--tenue`. L'horloge de ce chemin est simulée (`fast_offscreen.rs` l. 4-7) : c'est
  un CALCUL sur images émises, pas une mesure d'affichage.
- **Contraintes de la commande, vérifiées dans le code.** `--store raw` exige `--states N` et refuse
  une taille de N × L × H octets au-delà de `--max-raw-mb` (`apps/desktop/src/fast_args.rs`
  l. 461-474), qui vaut 1024 Mo par défaut (même fichier, l. 68). Un état de 3200 × 2000 pèse
  6,4 Mo : au plus 160 états par défaut, environ 11 s à 14,475 états/s (CALCUL). CU-12 demande,
  pour chaque émetteur obligatoire, au moins une période complète du programme et 60 s d'émission
  (ADR 0015, § U4, CU-12, « Nombre »). La période d'un programme FF1-H vaut 16, 32 ou 64 états
  (`fast_args.rs` l. 18-20) : la durée de 60 s domine. Dimensionnement (CALCUL) : en 3200 × 2000 à
  120 Hz, tenue 8, 60 s × 14,475 états/s = 869 états et 5,56 Go ; en 1280 × 720 à 60 Hz, tenue 8,
  60 s × 7,5 états/s = 450 états et 415 Mo, sous la borne par défaut. Commandes prévues (NOT RUN) :

  ```
  vorqalux-tx send FICHIER --profile fast --offscreen DOSSIER --screen 3200x2000 --hz 120 --store raw --states 869 --max-raw-mb 5600
  python -E -P -B -X utf8 research/tools/confort_visuel/caracteriser.py DOSSIER/states.raw --dims 3200x2000 --hz 120 --tenue 8 --pas-mm P --distance-mm D --json SORTIE.json --texte SORTIE.txt
  vorqalux-tx send FICHIER --profile fast --offscreen DOSSIER2 --screen 1280x720 --hz 60 --store raw --states 450
  python -E -P -B -X utf8 research/tools/confort_visuel/caracteriser.py DOSSIER2/states.raw --dims 1280x720 --hz 60 --tenue 8 --pas-mm P --distance-mm D --json SORTIE2.json --texte SORTIE2.txt
  ```

  et de même pour chaque programme FF1-H (`--program`, `main.rs` l. 32-34), avec la tenue de la
  prise. P et D sont le pas réel et la distance minimale plausible de la configuration
  (HYPOTHÈSES tant qu'ils ne sont pas mesurés). Le disque doit avoir la place des 5,56 Go ; à
  défaut, deux émissions de 435 et 434 états ne sont pas équivalentes à une seule (rien, dans le
  code lu, ne garantit qu'une seconde émission reprenne la suite exacte de la première) et ne
  sont pas proposées. L'outil lit `states.raw` par projection en mémoire ; en 3200 × 2000, avec un
  champ d'environ 1111 × 834 px (pas de 0,094 mm, 600 mm), il examine environ 2,4 millions de
  positions et garde environ 0,3 Mo par changement d'état et par historique, soit de l'ordre de
  0,5 Go pour 869 états, plus de l'ordre de 1 Go de tableaux par pixel (CALCUL d'ordre de grandeur,
  durée non mesurée, NOT RUN) ; `--pas-champ` réduit l'historique au prix d'une sous-estimation
  bornée et publiée.
- **Émissibilité en 1280 × 720 à M = 20.** L'émetteur refuse avant toute préparation un programme
  dont un type n'a aucun bloc sur l'écran de l'émission (`fast_args.rs` l. 18-22 ;
  `framing_for`, l. 572-602). Selon l'ADR 0015, § U7, point 6, et l'ADR 0012, § 6 bis, la cellule
  de 8 px n'a aucun bloc à M = 20 sur 1920 × 1080, donc aucun sur 1280 × 720 : un programme qui
  contient `c8:0`, comme G-C (`c2:3x4,c2:2x3,c4:3x4,c8:0x5`), sera refusé en 1280 × 720 à M = 20.
  Pour les types de 2 et 4 px, aucun document lu ne donne la capacité en 1280 × 720. Ordre de
  grandeur (CALCUL, HYPOTHÈSE : pilotes et réserve dans la même proportion que pour c8 en
  1920 × 1080, où 16 150 cellules donnent D = 15 886) : la zone de données mesure 880 × 320 px
  (`crates/fast/src/layout.rs` l. 144), soit 70 400 cellules de 2 px (largement plus que les
  16 576 d'un bloc) et 17 600 cellules de 4 px (environ 17 300 après pilotes, à peine au-dessus de
  16 576 : un bloc au plus, verdict incertain à ce calcul). Le programme G-A (`c2:3x10,c2:0x6`)
  est donc probablement émissible, G-C ne l'est pas ; pour les types de 4 px, seul le refus ou
  l'acceptation de la commande le dira (NOT RUN). Caractériser G-C sur l'émetteur minimal demande
  une autre configuration (autre M, autre surface d'émission), qui fait un autre candidat au sens
  de l'ADR 0015, § U7, point 6, et se qualifie séparément (complément du 2026-12-06).
- **P0, export d'images** : `vorqalux export-frames FICHIER --out DOSSIER --count N [--scale S]
  [--lanes bhvd] [--refresh 60]` (`apps/cli/src/cli.rs` l. 53-73) écrit une image PNG par
  présentation réelle, les états tenus apparaissant comme images identiques successives
  (`apps/cli/src/export.rs` l. 1-3, l. 134), et `frames.json` avec la fréquence, que l'outil lit.
  Attention : `--scale` vaut 4 par défaut, pas le facteur de l'écran réel (7 sur 3200 × 2000) ; le
  grain se règle par `--scale` ou par la géométrie passée à l'outil.
- **Critère d'acceptation de REC-CONF-02** : « sorties archivées et reproduites deux fois » sur ces
  rendus ; à faire quand les binaires sont disponibles.

Mesure sur écran physique (MESURE, NOT RUN), à écrire avant la première prise :

- luminance en cd/m² des niveaux émis (noir, blanc, niveaux P0) au luminancemètre, au réglage de
  luminosité de la prise ; c'est ce qui permet d'appliquer les seuils de l'UIT-R ;
- modulation du rétroéclairage et réponse temporelle de la dalle par photodiode rapide
  (échantillonnage d'au moins 20 kHz recommandé par la CIE TN 006, § 4.2.2 ; résolution
  suffisante pour des modulations de moins de 0,3 %, § 4.2.3) : profondeur de
  modulation, fréquence, temps de montée, tenue réelle des états ;
- géométrie : pas réel, surface effective d'émission, distance minimale plausible de chaque
  configuration (fenêtre, plein écran, téléphone, vidéoprojecteur) ;
- aperçu caméra du récepteur : capture de l'écran du téléphone pendant une réception, puis passage
  dans l'outil (moiré, variations de grande taille) ;
- comparaison de l'outil avec un analyseur reconnu sur les mêmes séquences.

## 10. Pistes à explorer plus tard (REC-CONF-03 ; aucune conclusion)

Conduire ces explorations et mesurer les compromis est une EXIGENCE FERME de travail (arbitrage
§ 5 ; ADR 0015, § U8.2, OU-5 ; § 0 de ce rapport) ; leurs résultats sont des OBJECTIFS
EXPÉRIMENTAUX. « Plus tard » désigne l'ordre des travaux (REC-CONF-03 après REC-CONF-02), pas une
option. Chaque piste est à évaluer sérieusement ; une piste démontrée inefficace peut être
abandonnée avec justification écrite et résultat négatif conservé (complément du 2026-12-06).

1. **Modulations à densité constante.** Maintenir constant le nombre de cellules claires de chaque
   bloc de la taille de 0,1° (codes à poids constant) rend la moyenne de bloc invariable, ce qui va
   au-delà de l'exception. Tension relevée (CALCUL) : la modulation hiérarchique de la directive du
   2026-12-05, § B, porte le bit fondamental par la densité d'un bloc 2 × 2 (une ou trois cellules
   blanches sur quatre, moyenne 0,25 ou 0,75, écart 0,5) ; de même la voie B de P0 (écart 0,40).
   Les couches robustes portées par la luminance moyenne locale sont précisément celles dont les
   variations survivent au moyennage spatial, donc les moins « fines » au sens du glossaire.
2. **Contraintes de transition temporelle.** Cadence d'états de moins de 6 par seconde, avec une
   marge, pour les motifs non fins (exactement 6 n'est admis que sous la convention D3 de fenêtre
   semi-ouverte, frontière sensible à la cadence réelle de l'écran, MESURE NOT RUN ; § 4.4) ; ou
   limitation de la part de surface qui change à chaque état sous 25 % de tout champ. Coût en débit
   à chiffrer.
3. **Répartition des variations lumineuses.** Étaler un changement d'état sur plusieurs
   rafraîchissements, chaque rafraîchissement ne changeant qu'une partie de la surface. Avertissement :
   une telle répartition passerait la lecture D5 de l'outil sans changer le nombre de flashs par
   pixel ; elle pourrait n'être qu'un contournement de la mesure. Avis compétent indispensable avant
   de lui accorder un effet.
4. **Contraintes spatiales.** Cellules sous 0,1° à la distance minimale annoncée ; voisinages
   équilibrés (pas de grande plage uniforme qui bascule d'un bloc) ; examen des structures
   régulières (pilotes, règles, anneaux) au regard de la ligne directrice 2 de l'UIT-R.
5. **Modulation chromatique à luminance constante.** La CIE note la faible sensibilité temporelle des
   voies chromatiques ; mais le critère du rouge saturé s'applique sans condition de luminance
   (WCAG, UIT-R), et la capacité des canaux de chrominance est une autre question (directive du
   2026-12-05, § E).
6. **Modulation temporelle complémentaire à haute fréquence.** Des travaux d'antériorité visent une
   communication écran vers caméra peu ou pas perceptible (InFrame++ 2015, ChromaCode 2018 :
   `research/reports/ANTERIORITE_multipriorite.md` l. 572 et l. 580). Leurs débits utiles rapportés
   (70 à 120 kbit/s) et leurs conditions (écrans à 120 Hz) sont à relire avant toute comparaison.
7. **Compromis.** Pour chaque piste : débit, contraste optique, robustesse, confort (grandeurs de
   l'outil), mesurés dans les mêmes conditions que la frontière de Pareto (arbitrage § 4 ;
   `research/reports/PARTAGE_flux_plan.md`, qui publie le confort comme attribut).

## 11. Limites, NOT RUN et points ouverts

- Aucune MESURE physique ; aucun rendu réel de l'émetteur analysé (§ 9). La caractérisation de
  FF1 en 3200 × 2000 demande `--states 869 --max-raw-mb 5600` et 5,56 Go de disque ; en
  1280 × 720 à M = 20, un programme qui contient `c8:0` (G-C) est refusé par l'émetteur, et
  l'émissibilité des types de 4 px est incertaine (§ 9).
- Arrêt immédiat non démontré sur l'émetteur de bureau : fenêtre de diffusion qui ne se ferme pas,
  signalée le 2026-12-02, non élucidée (MATRIX.md, § 6 ; ADR 0009). Arrêt indépendant du fil de
  rendu, attente bornée et essai de rendu bloqué à faire avant toute démonstration (§ 6).
- Mode « css » de l'outil à l'échelle de la Note 1 (0,1° = 3,41 px) : choix précisé par
  délégation, révisable par le propriétaire ; l'échelle de 96 ppi reste disponible en géométrie
  physique (§ 2.2).
- D8, limite connue : bande d'au plus r pixels exemptée du côté grossier d'une frontière avec un
  motif fin ; effet sur une zone grossière plus étroite qu'un champ non évalué (§ 7).
- D7, faux positif connu sur les rouges très sombres (TEST t12) ; seuil de luminance minimal du
  rouge non retenu, à arbitrer (§ 7).
- Géométries supposées (pas de 0,0942, 0,1799 et 0,2479 mm ; distances de 30 et 50 cm) : HYPOTHÈSES.
- Interprétations D5, D7 et D8 de l'outil : précisées par délégation, révisables par le
  propriétaire ; à soumettre à un avis compétent (ADR 0015, § U8.3, « OU-5 reste »).
- IEEE 1789 : statut lu sur la page (« Inactive-Reserved Standard », 2026-03-26), texte et seuils
  non lus ; ISO 9241-391 : non lu ; outils Harding FPA et PEAT : non consultés.
- La lecture des critères (§ 4.6) n'est pas une évaluation de risque ni de gêne ; aucune source lue
  ne chiffre la gêne d'un bruit dense durable.
- Interpréteur : `python -E -P -B` au lieu de `python -I`, qui masque sur ce poste le dossier des
  paquets de l'utilisateur où NumPy et OpenCV sont installés ; `-P` garde la protection contre les
  modules du dossier courant, `-B` n'écrit aucun `__pycache__`.
