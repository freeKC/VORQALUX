# Identité visuelle VORQALUX, version 1

Ressources graphiques de VORQALUX : symbole, logotypes, icône, bannières, aperçu social et six
schémas, en anglais et en français, en thème clair et sombre. Elles viennent du kit de marque v1
préparé pour la vitrine du dépôt public. Cette identité est une **proposition**, à valider par le
propriétaire ; elle doit servir de base commune aux futures applications, à la documentation des
bibliothèques (SDK) et au futur site officiel. Elle ne préjuge pas de la disponibilité juridique du
nom ni du logo.

## Contenu

- `brand/` : symbole (`logo-symbol-*`, versions dark, light, black, white), logotypes horizontal et
  empilé, base d'icône d'application (512 × 512, pas un paquet Android ou iOS final), bannières
  EN / FR, aperçu social EN / FR (1280 × 640) ; SVG (sources) et PNG (exports).
- `diagrams/` : six schémas × deux langues × deux thèmes, en SVG.
- `CHARTE.md` : charte graphique et éditoriale du kit, recopiée sans changement.
- `palette.json`, `tokens.css` : couleurs, mêmes valeurs que le kit.

## Règles d'emploi (résumé de `CHARTE.md`)

- Nom : **VORQALUX**, en capitales, sans espace. Signature : **Data travels as light.** (« Les
  données voyagent par la lumière. »). La phrase « Any screen. Any camera. Any file. One optical
  signal. » est une **vision**, jamais une garantie de compatibilité.
- Version dark sur fond sombre, light sur fond clair ; black et white pour l'impression. Ne pas
  déformer, recolorer ni ombrer ; marge libre d'au moins 15 % de la largeur autour du symbole ;
  vérifier la lisibilité sous 32 px.
- Pas de cyan (`#43DDFF`) comme texte sur fond blanc ; ne jamais coder une distinction scientifique
  par la seule couleur : garder les libellés de statut.
- Pas de clignotement ni d'animation imitant un signal en cours de transmission dans les visuels.
- **Niveau de preuve** : chaque schéma garde sa légende de maturité (démontré, en développement,
  objectif ou vision). Les schémas 02 et 05 montrent une architecture cible ; le 04, la collecte
  multicapteur mise en œuvre, sans gain démontré ; les pourcentages du 03 sont illustratifs ; le
  motif des écrans n'est pas une trame VORQALUX réelle ; la feuille de route (06) est à tenir à jour
  avec les rapports. Aucun chiffre de banc n'est inscrit dans les illustrations.

## Palette

| Couleur | Hex | Usage |
|---|---|---|
| Deep Space | `#071827` | fond sombre |
| Photon Blue | `#43DDFF` | signature, accents sur sombre |
| Spectrum | `#9274FF` | accents secondaires |
| Verified | `#259D7D` | éléments de réussite |
| Light Surface | `#F1F5F9` | fond clair |
| Light Ink | `#122D42` | texte sur clair |
| Light Accent | `#087EAA` | accents et liens sur clair |
| Muted Dark | `#A6BBD0` | texte secondaire sur sombre |
| Muted Light | `#52677B` | texte secondaire sur clair |
| Warning | `#D99A45` | avertissements |

Typographie : les SVG utilisent Arial, Helvetica, sans-serif (aucune police embarquée) ;
applications et site : pile système `system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI",
sans-serif`, et une pile monospace système pour le code.

## Retouches par rapport au kit

Une seule : dans six SVG (`brand/banner-en-dark.svg`, `banner-en-light.svg`, `banner-fr-dark.svg`,
`banner-fr-light.svg`, `logo-horizontal-dark.svg`, `logo-horizontal-light.svg`), le tiret long
des éléments `<title>` et `<desc>` (deux occurrences par fichier) est remplacé par un point médian
(« VORQALUX · Data travels as light. »), selon la règle typographique du dépôt. Rien d'autre n'est
changé : dessin, couleurs et textes visibles sont ceux du kit. Les PNG, les schémas, `CHARTE.md`,
`palette.json` et `tokens.css` sont identiques au kit. Les SVG ne contiennent ni script ni lien
externe ; les PNG ne portent aucun bloc de métadonnées.

Le rendu réel des SVG sur GitHub (clair, sombre, mobile) reste à vérifier avant publication.
