# Spécification du protocole VORQALUX : projet de version 1.0

**Statut : document de travail, candidat à la version 1.0, daté du 2026-12-27.** Ce n'est pas encore
la version 1.0. Mis à jour le 2026-12-28 : parties informatives pour l'application de bureau 0.3.5, et section 16
(profil universel, candidat).

## Ce que contient ce dossier

Le texte est en anglais. Il décrit ce que les applications publiées émettent et reçoivent
aujourd'hui, avec assez de détail pour qu'une personne compétente puisse écrire un émetteur ou un
récepteur sans lire le code.

| Partie | Contenu |
|---|---|
| [README.md](README.md) | statut, résumé, sommaire |
| Sections 1 à 6 | conventions, puis un chapitre par domaine de l'ADR 0017 : transport, contenus et manifeste, code fontaine, profil optique FF1 révision H, capacités |
| Sections 7 à 9 | comportement du récepteur (états et transitions compris) et de l'émetteur, reconnaissance d'un texte ou d'un lien reçu |
| Sections 10 à 12 | identifiants, conformité (exigences numérotées et vecteurs de test), sécurité, photosensibilité, propriété intellectuelle |
| [Section 13](13-path-to-1.0.md) | ce qui manque avant la version 1.0, point par point |
| [Section 14](14-open-questions.md) | questions au propriétaire du projet, points non établis, divergences relevées entre les documents et le code |
| [Section 16](16-universal-profile.md) | profil universel **candidat** : type universel, en-tête, identifiants proposés ; ni gelé, ni qualifié, ni employé par les applications |
| Annexes A à D | valeurs de contrôle, notes de réalisation et réglages des émetteurs publiés, profil historique P0, sources de chaque exigence (fichier et ligne) |

## Ce qu'il faut savoir

- **FF1 est un profil expérimental historique** (ADR 0014). Ses identifiants sont gelés, mais il ne
  deviendra pas tel quel le profil public. La version 1.0 attend un profil universel : un candidat est
  désigné depuis le 2026-12-28 ([ADR 0023](../../adr/0023-designation-du-profil-universel-candidat.md)),
  son format est écrit dans le moteur sous des identifiants d'essai ; il reste à l'émettre, à le recevoir et à le qualifier.
- **Ce qui manque surtout** : la qualification de ce profil et ses identifiants définitifs, une seconde implémentation
  écrite depuis la seule spécification, un corpus de conformité, la mesure avec deux récepteurs
  différents en même temps, la gouvernance.
- **Le protocole garantit l'intégrité, rien d'autre.** Le contenu, son nom et sa taille sont émis en
  clair, et rien n'identifie l'émetteur.
- Hors périmètre, cités seulement : le chiffrement optionnel (ADR 0021), l'envoi de plusieurs
  fichiers (ADR 0020), le manifeste V2 (ADR 0016).

- **Les images clignotent.** Avec les réglages par défaut, une émission change toute la trame jusqu'à
  20 fois par seconde ; davantage avec une application de bureau antérieure à la 0.3.5 sur un écran qui
  dépasse 120 Hz. Lire
  l'avertissement de la [section 12.3](12-considerations.md#123-photosensitivity).

## Quel texte fait foi

Ce texte se veut suffisant : il ne renvoie ni au code ni au kit pour ce qu'il définit. Tant qu'il
est un projet, un écart avec ce que font les applications est un défaut du texte, à signaler. En
attendant la correction, le kit d'origine ([`DOSSIER.md`](../DOSSIER.md)) prévaut pour les formats
qu'il définit, et le code en service pour FF1.
