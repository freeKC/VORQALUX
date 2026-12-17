# Séance I : mode d'emploi (projet du 2026-12-11, non gelé)

> Séance close. Ce document est laissé dans son état d'origine : ses commandes et ses chemins
> valent au commit `24c0d2f`, dernier commit avant le rangement du dépôt du 2026-12-17 (le labo
> et les rapports sont depuis sous `research/`). Pour les rejouer :
> `git worktree add <dossier> 24c0d2f`. Voir `research/README.md`, « Pièces figées ».

Objet : pureté des règles latérales 0,70 (P) contre défaut 0,95 (D), en temps réel sur le téléphone,
politique de production active (saut par type, dégradation, égaliseur coupé). Fait foi :
`docs/reports/data/i_seance/registre_I_projet.json` (puis `registre_I.json` figé) ; outils :
`lab/tools/seanceI/` (réutilisent `seanceH/conduite_H.sh` et `seanceG/`). Rien ici n'est une mesure.

## 0. Règles

- Téléphone S24PLUS-A TENU À LA MAIN, en paysage, branché en USB (banc de mesure). Émission : dalle du
  portable 3200 × 2000 à 120 Hz, HDR coupé ; index lu par `ecran_I` dans la liste ENTIÈRE des écrans.
- Avant TOUT plein écran : phrase d'avertissement (§ 2), puis « go » écrit du propriétaire.
- Pendant l'émission, consignes DITES par le PC ; aucun résultat dit. Pause seulement à sa demande, entre
  deux essais ou deux blocs, notée au journal.
- Un appel Bash par commande, préfixe `. $S/env_I.sh && ` ($S en toutes lettres, sans espace) ;
  `installer_I`, `mise_en_route_I` et `bloc_I` EN ARRIÈRE-PLAN : attendre leur ligne « ; code N ».
- INTERDIT : compter avant le gel publié ; toucher l'émetteur entre deux essais comptés ; `--brut` ;
  décoder hors ligne pendant l'émission ; commit sous les outils ou `i_seance` entre gel et fin.

## 1. Avant l'arrivée du propriétaire (sans téléphone)

1. `bash lab/tools/seanceI/preparer_seance_I.sh binaires --seance $S` (avec `--compiler` pour reconstruire :
   une seule construction à la fois) ; contrôle : `.so` de l'APK = `crates/ffi/jniLibs`, chaîne
   `ruler_purity`, aucune permission INTERNET.
2. Décision `bloc_2` écrite au projet (`oui_si_temps` ou `non`) ; `python -I -B -X utf8
   lab/tools/seanceI/seance_I.py --controler` ; commit du projet et des outils.
3. GEL : `seance_I.py --figer --seance $S` ; commit de `registre_I.json` SEUL ; SHA-256 publié.
4. `preparer_seance_I.sh finaliser --seance $S` (registre FIGÉ vérifié, outils figés, `env_I.sh`, écran).
5. `bash lab/tools/seanceI/test_seance_I.sh` (essai à blanc) ; `emission_hors_ecran_I` (aucune fenêtre).

## 2. Phrases exactes

- Accueil : « Pendant chaque émission, l'écran du portable sera entièrement couvert ; je vous parlerai
  par les haut-parleurs du PC. N'appuyez sur aucune touche ; Échap arrête l'émission en cas de besoin.
  Les haut-parleurs sont-ils audibles ? »
- Avant l'installation : « Je mets à jour l'application VORQALUX sur le téléphone (ses données restent). »
- Avant l'émission : « Je vais lancer l'émission EN PLEIN ÉCRAN. Avertissement : la diffusion fait
  scintiller des motifs à 5 à 20 Hz ; déconseillé aux personnes photosensibles ; ne fixez pas l'écran.
  Répondez « go » pour lancer. »
- Dit par les fonctions : « Essai i sur n. Visez l'écran. » ; début de bloc : distance (64 puis 32 cm) ;
  « Terminé. Baissez le téléphone. » Le téléphone bipe au départ réel et deux fois à la fin.

## 3. Séquence du jour (préfixe omis ; durées CALCULÉES)

```text
accueil_I ; phrases d'accueil                                   # 2 min
installer_I                     # après la phrase ; arrière-plan   # 1 min
nettoyer_H                      # sorties anciennes effacées      # 0,5 min
emission_I → phrase, « go » ; emission_I go                     # 1 min
mise_en_route_I                 # HORS COMPTE, P, 30 s ; code 31 = arrêt   # 1,5 min
bloc_I 1                        # 64 cm, D P P D P D D P, 90 s au plus     # 13 min (17 au pire)
bloc_I 2                        # 32 cm, D P P D, 60 s ; code 33 = omis    # 4 min
emission_arreter ; dire "Posez le téléphone. C'est fini pour vous."          # 0,5 min
```

Total nominal 23,5 min ; au pire 30 min (bloc 2 omis par la règle des 22 min).

## 4. Échecs

- `ecran_I` / `emission_I` 25 : dalle absente ou ambiguë, HDR actif (Win + Alt + B), pas à 120 Hz ;
  29 : une émission vit déjà.
- `installer_I` en échec (signature différente) : NE PAS désinstaller ; séance reportée, le dire.
- `mise_en_route_I` 31 : pureté non appliquée : aucun bloc ; 1 : refaire une fois, sinon reporter.
- `bloc_I` 32 : registre non FIGÉ ; 29 ou 23 : émission absente ; 31 : pureté non conforme (arrêt) ;
  30 : deux nuls techniques de suite d'une variante (arrêt) ; « jamais visé » : refait une fois.
- Redémarrage du téléphone ou Échap : essais faits gardés ; nouvelle émission (phrase, « go ») ; UNE reprise :
  `VQ_I_SUFFIXE=bis bloc_I <n> --depuis <essai suivant>` ; l'essai interrompu est NUL technique.

## 5. Après la séance

`depouiller_I` (tableau par essai, verdict selon le registre gelé : FAVORABLE, NEUTRE, DÉFAVORABLE ou
NON_CONCLUANT) ; chaque prédiction PI-1 à PI-7 « tenue », « démentie » ou « non jugeable » ; rappeler
`ne_pourra_pas_etre_conclu`. Rien de copié dans le dépôt sans masque (numéro de série, chemins).
