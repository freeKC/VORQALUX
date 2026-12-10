# Séance H : mode d'emploi (projet du 2026-12-09, corrigé après relecture adverse, non gelé)

Objet : volet A, apport d'un capteur supplémentaire au meilleur monocaméra connu (principal 3840 × 2160
seul, R, contre le même flux plus l'ultra grand-angle 1920 × 1080, M), en temps réel sur le téléphone ;
volet B, double distance (REC-G-20). Questions, règles, critères, prédictions :
`docs/reports/data/h_seance/registre_H_projet.json` (fait foi). Déroulé et durées : `plan_H.tsv`
(`lab/tools/seanceH/plan_h.py --durees`). Outils : `lab/tools/seanceH/`. Rien ici n'est une mesure.

## 0. Règles (toujours)

- Téléphone S24PLUS-A TENU À LA MAIN, en paysage, aucun support, branché en USB (banc de mesure).
- AVANT TOUT PLEIN ÉCRAN (chaque `emission_H … go`) : phrase d'avertissement (§ 2), puis « go » écrit.
- Pendant une émission, l'écran unique est couvert et le clavier pris : aucune question écrite ; les
  consignes sont DITES par le PC (`dire`, annonces de `mise_en_route_A`, `comparaison_A`, `cadrer_H`, `cap_H`).
- Un appel Bash par commande, préfixe `. $S/env_H.sh && ` ; `$S` = dossier de séance sur C:, hors dépôt,
  SANS espace, écrit en toutes lettres. `mise_en_route_A`, `comparaison_A` et `fin` EN ARRIÈRE-PLAN :
  attendre leur dernière ligne (« ; code N ») avant toute autre commande.
- INTERDIT : compter quoi que ce soit avant le gel publié ; relancer ou toucher l'émetteur entre deux essais
  ou prises comptés d'une émission ; décoder pendant une émission ; `--brut` ; copier dans le dépôt un brut,
  `run.json`, `session.env` ; `git add -A` ; tout commit sous les chemins suivis (`geler_registre_H.py
  --suivis`) entre le gel et la fin de la séance : le dire à toute personne qui travaille sur le dépôt.

## 1. La veille, sans le propriétaire

1. Décisions encore ouvertes (`decisions_avant_gel`, sauf `duree_mesure_A` et `bloc_A`, fixées à la mise
   en route) : écrire `choix` ; si un choix diffère de `plan_suppose`, adapter `plan_h.py` ou les règles,
   `plan_h.py --write`, aligner `plan_suppose`. Contrôle : `python -I -B -X utf8 lab/tools/seanceH/geler_registre_H.py --controler`.
2. Committer par chemins précis ; arbre propre sous les chemins suivis.
3. `bash lab/tools/seanceH/preparer_seance_H.sh construire --seance $S --binaires-G <dossier bin de la séance G>`
   (aucun autre cargo ni gradle pendant ce temps) : `-p vorqalux -p vorqalux-desktop` (jamais `-p vorqalux-tx`),
   ff1-labreplay, APK ; exécutable non déclaré par cargo : code 3.
4. Essai à blanc : `bash lab/tools/seanceH/test_seance_H.sh` (41 contrôles, sans téléphone ni construction).

## 2. Phrases exactes

- Accueil, écran libre : « De combien de minutes disposez-vous ? » (60 ou plus : complète ; 40 à 59 :
  courte ; 25 à 39 : volet A de la courte seulement ; moins de 25 : séance reportée), puis `place_H`
  (règle de place). Puis : « Pendant chaque émission, l'écran sera entièrement couvert et le clavier pris ;
  je vous parlerai par les haut-parleurs du PC. N'appuyez sur aucune touche ; Échap arrête l'émission en cas
  de besoin. Les haut-parleurs sont-ils audibles ? »
- Avant chaque émission, écran libre : « Je vais lancer l'émission EN PLEIN ÉCRAN. Avertissement : la
  diffusion fait scintiller des motifs à 5 à 20 Hz ; déconseillé aux personnes photosensibles ; ne fixez
  pas l'écran. Répondez « go » pour lancer. »
- Volet A (dit par les fonctions) : « Essai i sur n : <configuration>. Replacez-vous, puis visez l'écran. »
  Le téléphone affiche « VISEZ L'ÉCRAN », bipe au départ réel (2 s de visée stable) et deux fois à la fin.
  Environ 32 cm, l'écran entier dans l'aperçu.
- Avant le gel : « Je fige le registre : quelques minutes de pause pour vous. »
- Volet B : `dire "Prise <étape> : téléphone en paysage, à environ <32 ou 64> centimètres de l'écran,
  l'écran entier dans l'image, ses quatre coins visibles. Je cadre d'abord."`

## 3. Séquence le jour même (préfixe omis)

```text
# Avant l'arrivée du propriétaire (arbre propre, même commit que la construction ou seul le projet changé) :
touch <travail>/wf/PAUSE_SEANCE ; session Windows ouverte, secteur, 120 Hz, HDR coupé, haut-parleurs allumés
bash lab/tools/seanceH/preparer_seance_H.sh finaliser --seance $S --mise-en-route --reglages-de <session.env de G> --ecran <index 3200 × 2000>
etat_seance_H ; place_H                 # accueil, phrases, variante
emission_H A → phrase, « go » ; emission_H A go      # émission de MISE EN ROUTE (étiquette H-A-MR)
mise_en_route_A courte|complete          # EN ARRIÈRE-PLAN ; hors registre ; 4 à 14 min
emission_arreter                         # écran libre ; lire $S/mise_en_route/resume_mise_en_route.txt
# GEL (propriétaire en pause, 5 à 10 min) : écrire duree_mesure_A et bloc_A tels que la règle les donne,
# committer le projet, geler_registre_H.py --figer --seance $S, committer registre_H.json SEUL, publier
# son SHA-256, puis : preparer_seance_H.sh finaliser --seance $S --reglages-de … --ecran …   (sans --mise-en-route)
emission_H A → phrase, « go » ; emission_H A go      # émission comptée H-A
comparaison_A principal                  # EN ARRIÈRE-PLAN ; 8 essais R M M R R M M R (repli : « secondaire »)
comparaison_A secondaire                 # complète seulement, et seulement si 30 min au plus depuis l'accueil
emission_arreter                         # « ouvrez l'application VORQALUX Lab Capture » ; bash "$R" --status
emission_H B20 → phrase, « go » ; emission_H B20 go
dire "…" ; cadrer_H HB-E5-1 ; cap_H HB-E5-1          # 1280 × 720, 64 cm, 58 s ; puis (complète) HB-E5p-1,
dire "…" ; cadrer_H HB-E5-2 ; cap_H HB-E5-2          # HB-E5p-2 (640 × 360, 32 cm) avant HB-E5-2
emission_arreter                         # complète, si M32 gardé et moins de 45 min écoulées :
emission_H B32 (« go ») ; HB32-E5, HB32-E5p ; emission_arreter
dire "Posez le téléphone, toujours branché. C'est fini pour vous."
fin                                      # EN ARRIÈRE-PLAN, sans le propriétaire
```

Durées CALCULÉES : courte 29,7 min nominale (58,1 défavorable avant omissions) ; complète 51,1 (96,5
avant omissions ; les omissions par le temps la bornent à une heure). `cadrer_H` : jusqu'à « CONSIGNE :
bon », 4 essais au plus, puis filmer et consigner.

## 4. Échecs

- Mise en route : rapport absent, refus ou redémarrage du téléphone : volet A NON lancé, volet B seul
  (le dire, le publier). Combinaison refusée ou instable : la règle donne le REPLI (`bloc_A = repli`,
  `comparaison_A secondaire` à la place du principal).
- `emission_H … go` 25 : HDR, écran pas à 120 Hz, index d'écran faux ; 29 : une émission vit déjà.
- `comparaison_A` 32 : registre pas FIGÉ ou phase de mise en route (refaire `finaliser` sans
  `--mise-en-route`). 29 : émission absente. Arrêt 23 (émission absente avant un essai), 30 (deux échecs
  techniques de suite d'une configuration), 31 (essai refusé) : essais faits gardés ; 30 et 31 arrêtent le
  volet A (le dire). « Jamais visé » : refait une fois automatiquement.
- Redémarrage du téléphone pendant un bloc : attendre, déverrouiller ; si 10 min restent, UNE reprise sur
  une émission vivante : `VQ_H_SUFFIXE=bis comparaison_A <bloc> --depuis <essai suivant>` ; tous les essais
  comptés des deux parties sont réunis ; l'essai interrompu est un échec technique ; ordre non équilibré, écrit.
- `cap_H` / `cadrer_H` 29 : émission absente ou de mauvais module ; autres codes de `cap` : § 5 du mode
  d'emploi de la séance G (une reprise « -bis » au plus).
- Échap pressé : l'émission meurt ; nouvelle émission déclarée (phrase, « go ») ; pour le volet B, les
  prises de part et d'autre ne forment plus une paire.

## 5. Après la séance (sans le propriétaire)

1. ATTENDRE la fin de `fin` ; `etat_seance_H` ; retirer le verrou de pause des constructions.
2. Volet A : `python -I -B -X utf8 $H_GEL/lab/tools/seanceH/analyse_H_A.py --volet $S/volet_A-<bloc>
   [$S/volet_A-<bloc>-bis] --registre $S/registre_H.json --variante <v> --json …` : seule analyse qui conclut.
3. Volet B : `decoder_B HB-E5-1 HB-E5-2 …` (verdict du produit, ff1-run) ; `admission_par_type.py
   $S/decodages/<prise> --plateforme-verdict oui` ; sur la machine de calcul, après déchargement vérifié des
   bruts : `c_prise.sh` (« sans » et « gardée », QB2) et `r_prise.sh … ref 0.80 0.70`, une prise à la fois.
4. Rapport : chaque prédiction « tenue », « démentie » ou « non jugeable » ; écarts au plan ; ce qui ne
   peut pas être conclu (`ne_pourra_pas_etre_conclu`) ; mise en route publiée comme ne comptant pas.

## 6. NOT RUN à la rédaction

Construction réelle, gel, `finaliser` hors simulation, lecture d'écran, `emission_H … go`, tout adb réel
(dont la combinaison 3840 × 2160 + 1920 × 1080 jamais essayée), `decoder_B` réel, outils de diagnostic à
M = 32 ; M = 32 seulement décodé en SIMULATION.
