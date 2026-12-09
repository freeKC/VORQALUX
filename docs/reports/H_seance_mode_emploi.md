# Séance H : mode d'emploi (projet du 2026-12-09, non gelé)

Objet : volet A, comparaison monocaméra contre multicapteur en réception temps réel sur le téléphone
(MS4) ; volet B, double distance (REC-G-20). Questions, exclusions, critères et prédictions :
`docs/reports/data/h_seance/registre_H_projet.json` (fait foi). Déroulé et durées : `plan_H.tsv`
(`lab/tools/seanceH/plan_h.py --durees`). Outils : `lab/tools/seanceH/`. Rien ici n'est une mesure.

## 0. Règles (toujours)

- Téléphone S24PLUS-A TENU À LA MAIN, en paysage, aucun support, branché en USB (banc de mesure).
- AVANT TOUT PLEIN ÉCRAN (chaque `emission_H … go`) : dire la phrase d'avertissement (§ 2), puis ATTENDRE
  le « go » écrit du propriétaire. Sans « go », rien.
- Pendant une émission, l'écran unique est couvert et le clavier pris : aucune question écrite ; les
  consignes sont DITES par le PC (`dire`, annonces de `comparaison_A`, `cadrer_H`, `cap_H`, `fin`).
- Un appel Bash par commande, préfixe `. $S/env_H.sh && ` (`$S` écrit en toutes lettres, SANS espace) ;
  la dernière ligne finit par « ; code N ». `comparaison_A` et `fin` EN ARRIÈRE-PLAN : attendre leur
  dernière ligne avant toute autre commande.
- INTERDIT : filmer avant la publication du registre FIGÉ ; relancer ou toucher l'émetteur entre deux
  essais ou prises d'une émission ; décoder pendant une émission ; `--brut` dans la comparaison ;
  copier dans le dépôt un brut, `run.json`, `session.env` ; `git add -A`.

## 1. Avant la séance, sans le propriétaire

1. Décisions (`decisions_avant_gel` du projet) : écrire chaque `choix` ; si un choix diffère de
   `plan_suppose`, modifier `plan_h.py` (ou la commande du volet A), `plan_h.py --write`, puis mettre
   `plan_suppose` = choix. Contrôle : `python -I -B -X utf8 lab/tools/seanceH/geler_registre_H.py --controler`.
2. Committer par chemins précis ; arbre propre sous `geler_registre_H.py --suivis`.
3. Construction (≈ 5 à 20 min ; aucun autre cargo ni gradle pendant ce temps) :
   `bash lab/tools/seanceH/preparer_seance_H.sh construire --seance $S --binaires-G <dossier bin de la séance G>`.
   Elle construit `-p vorqalux -p vorqalux-desktop` (jamais `-p vorqalux-tx`, qui laisserait un vieil
   émetteur en place sans message), ff1-labreplay et l'APK, et refuse un exécutable non déclaré par cargo.
4. Gel : `python -I -B -X utf8 lab/tools/seanceH/geler_registre_H.py --figer --seance $S` (code 0,
   affiche le SHA-256) ; committer `docs/reports/data/h_seance/registre_H.json` SEUL ; publier le SHA-256.
5. `bash lab/tools/seanceH/preparer_seance_H.sh finaliser --seance $S --reglages-de <session.env de G>
   --ecran <index de l'écran 3200 × 2000>` : vérifie le registre, fige les outils, écrit `env_H.sh`, lit
   l'écran sans fenêtre (l'index varie d'une configuration à l'autre : le lire dans sa sortie) et la place
   (courte 4,99 Gio, complète 9,10 Gio).
6. Le jour même : `touch <travail>/wf/PAUSE_SEANCE` (aucun cargo) ; session Windows OUVERTE ; PC sur
   secteur ; écran à 120 Hz ; HDR coupé ; haut-parleurs allumés ; téléphone branché, déverrouillé.

Essai à blanc (sans téléphone ni construction) : `bash lab/tools/seanceH/test_seance_H.sh` (24 contrôles).

## 2. Phrases exactes

- Début, écran libre : « De combien de minutes disposez-vous ? » (60 ou plus : variante complète ; 30 à
  59 : courte ; moins de 30 : volet A de la variante courte seulement). Puis : « Pendant chaque émission,
  l'écran sera entièrement couvert et le clavier pris : vous ne verrez plus cette conversation. Je vous
  parlerai par les haut-parleurs du PC. N'appuyez sur aucune touche ; Échap arrête l'émission en cas de
  besoin. Les haut-parleurs sont-ils audibles ? »
- Avant chaque émission, écran libre : « Je vais lancer l'émission EN PLEIN ÉCRAN. Avertissement : la
  diffusion fait scintiller des motifs à 5 à 20 Hz ; déconseillé aux personnes photosensibles ; ne fixez
  pas l'écran. Répondez « go » pour lancer. »
- Volet A (dit par `comparaison_A`) : « Essai i sur n : <configuration>. Replacez-vous, puis visez
  l'écran. » Le téléphone affiche « VISEZ L'ÉCRAN » et le nom de la configuration, bipe au départ réel
  (après 2 s de visée stable) et deux fois à la fin. Tenir à environ 32 cm, l'écran entier dans l'aperçu.
- Volet B, avant chaque prise : `dire "Prise <étape> : téléphone en paysage, à environ <32 ou 64>
  centimètres de l'écran, l'écran entier dans l'image, ses quatre coins visibles. Je cadre d'abord."`

## 3. Séquence (préfixe omis ; durées CALCULÉES, `plan_H.tsv`)

Variante courte (18,8 min nominale, 32,1 défavorable) :

```text
emission_H A            → phrase, « go »  ;  emission_H A go ; emission_etat
comparaison_A courte    # EN ARRIÈRE-PLAN ; 6 essais natif-4k s1 s0s1 s0s1 s1 natif-4k ; 8 à 15 min
emission_arreter        # écran libre : « ouvrez l'application VORQALUX Lab Capture » ; bash "$R" --status
emission_H B20          → phrase, « go »  ;  emission_H B20 go ; emission_etat
dire "…" ; cadrer_H HB-E5-1 ; cap_H HB-E5-1      # 1280 × 720, 64 cm, 58 s
dire "…" ; cadrer_H HB-E5-2 ; cap_H HB-E5-2      # omise si plus de 22 min écoulées au début du volet B
emission_arreter ; dire "Posez le téléphone, toujours branché. C'est fini pour vous."
fin                     # EN ARRIÈRE-PLAN, sans le propriétaire : 2,99 Gio, 2,5 à 5,7 min
```

Variante complète (37,4 min nominale, 60,9 défavorable) : `comparaison_A complete` (12 essais, ordre
A B C C B A A B C C B A, 15 à 28 min) ; puis sur H-B20 : HB-E5-1, HB-E5p-1, HB-E5p-2, HB-E5-2 (32 cm pour
E5p), HB-E5-app (priorité 3, accord du propriétaire, coudes sur la table, sans support) ;
`emission_arreter` ; `emission_H B32` (phrase, « go ») ; HB32-E5, HB32-E5p ; `emission_arreter` ; `fin`
(7,10 Gio, 5,9 à 13,5 min). À 45 min écoulées : omettre ce qui reste de priorité 3, puis l'émission B32.
`cadrer_H` : recommencer jusqu'à « CONSIGNE : bon », 4 essais au plus, puis filmer et le consigner.

## 4. Échecs

- `emission_H … go` 25 : HDR, écran pas à 120 Hz, index d'écran faux (DISPLAY_A de `session.env`) ;
  rien n'émet. 29 : une émission vit déjà (`emission_etat`).
- `comparaison_A` 29 : émission H-A absente ou différente, rien n'est lancé. Code final 23 : l'émission
  a changé ou est morte pendant le volet : essais postérieurs hors critère (registre). Un essai « jamais
  visé » n'est jamais remplacé.
- Redémarrage du téléphone ou de l'application : `comparaison_A` s'interrompt (essais suivants en échec
  technique). Attendre le redémarrage, déverrouiller ; si au moins 10 min restent, relancer UNE fois
  `VQ_H_SUFFIXE=bis comparaison_A courte` sur la MÊME émission (vivante : `emission_etat`) ; les deux
  blocs sont publiés, l'ordre n'est plus équilibré (écrit). Sinon arrêter le volet A et le publier.
- `cap_H` / `cadrer_H` 29 : émission absente ou de mauvais module. Autres codes de `cap` : § 5 du mode
  d'emploi de la séance G (une reprise « -bis » au plus, `fin` avant de relancer une prise « à vérifier »).
- Échap pressé par erreur : l'émission meurt ; nouvelle émission déclarée (phrase, « go ») ; pour le
  volet B, les prises de part et d'autre ne forment plus une paire.

## 5. Après la séance (sans le propriétaire)

1. ATTENDRE la fin de `fin` ; `etat_seance_H` ; retirer `PAUSE_SEANCE`.
2. Volet A : lire `$S/volet_A/bilan_comparaison.txt` ; appliquer les exclusions et le critère du registre
   (Q, séparation complète, rapport des médianes ≥ 1,15) essai par essai.
3. Volet B : `decoder_B HB-E5-1 HB-E5-2 …` (verdict du produit, admission par type, référence G) ; puis,
   sur la machine de calcul après déchargement vérifié des bruts : `c_prise.sh` (variante forme (ii)
   gardée, `G_arc.md` § 7) et `r_prise.sh … ref 0.80 0.70` (`G_rangees.md` § 8), une prise à la fois.
4. Rapport : chaque prédiction « tenue », « démentie » ou « non jugeable » ; écarts au plan ; ce qui ne
   peut pas être conclu (registre, `ne_pourra_pas_etre_conclu`).

## 6. NOT RUN à la rédaction

Construction réelle, gel, `finaliser` hors simulation, lecture d'écran, `emission_H … go`, tout adb réel,
`decoder_B` réel, décodage d'une prise à M = 32 par le produit et par les outils de diagnostic.
