# M3 : Émetteur Windows `vorqalux-tx` (apps/desktop)

Date : 2026-12-02. Poste : Windows 11 Pro 10.0.26220, Rust 1.100.1 (MSVC), portable hybride
Intel UHD Graphics + NVIDIA GeForce RTX 4060 Laptop GPU. Toutes les valeurs ci-dessous ont été
mesurées sur ce poste ; ce qui n'a pas été exécuté est marqué NOT RUN.

## 1. Ce qui a été construit

Crate `vorqalux-tx` (apps/desktop), un seul binaire, sous-système Windows :

| Module | Rôle |
|---|---|
| `main.rs` | CLI clap : `gui` (défaut), `displays`, `send`, `selftest` ; raccordement console |
| `app.rs` | boucle winit 0.30 commune ; création/destruction des fenêtres sur le thread principal ; Échap / Espace ; garde anti-veille |
| `control.rs`, `gui.rs` | fenêtre de contrôle egui 0.38 (egui-winit + egui-wgpu) : trois zones DOSSIER §9 |
| `prepare.rs` | préparation `TxSession::open` en thread de fond, progression réelle (octets), annulation |
| `broadcast.rs` | thread de rendu : adaptateur/périphérique wgpu 30 (DX12), Fifo, latence 1, `FramePipeline` (4 états d'avance), modulateur, mesure de cadence, gel pour l'auto-test |
| `gpu.rs` | pipeline optique dédié (texture `R8Uint`, `textureLoad`, cible `Bgra8Unorm`) |
| `overlay.rs` | bandeau d'informations egui dans la marge inférieure, découpé au rectangle du bandeau |
| `layout.rs`, `cadence.rs` | placement entier (marge minimale 16 px) ; tenues d'après la fréquence réelle |
| `displays.rs` | inventaire : winit (taille physique, position, échelle) + QueryDisplayConfig (fréquence rationnelle, HDR, GPU qui pilote la sortie) |
| `selftest.rs` | capture GDI, comparaison pixel par pixel tolérance 0, démodulation `vq_phy::Demodulator` |
| `win32.rs` | **seul module `unsafe`** (documenté) : `SetThreadExecutionState`, `AttachConsole`/`CONOUT$`, `GetProcessTimes`, `QueryDisplayConfig`/`DisplayConfigGetDeviceInfo`, `RegGetValueW` (VRR), `BitBlt`/`GetDIBits` |

Dépendances ajoutées (versions épinglées, licences lues dans les sources du registre) :
egui / egui-winit / egui-wgpu 0.38.0 (MIT OR Apache-2.0), wgpu 30.0.2 (MIT OR Apache-2.0),
winit 0.30.13 (Apache-2.0), rfd 0.18.0 (MIT), windows-sys 0.61.2 (MIT OR Apache-2.0),
pollster 0.4.0 (Apache-2.0 OR MIT), clap 4.5.42, serde 1.0.229, serde_json 1.0.154, png 0.18.1,
thiserror 2.0.21. Fonctions désactivées : `links` (webbrowser) et `clipboard` d'egui-winit,
portails XDG/Wayland de rfd, backends wgpu autres que DX12. Aucun socket.

### Garanties du chemin optique

- Fenêtre plein écran sans bordure (`Fullscreen::Borderless`) sur l'écran choisi ; le thread de
  rendu vérifie que la fenêtre mesure EXACTEMENT la résolution physique de l'écran (sinon
  erreur : protection contre la virtualisation DPI). Processus « per-monitor DPI aware » (winit).
- Octets sRGB du modulateur → texture `R8Uint` (entiers) → `textureLoad` à
  `(pixel − décalage) / échelle` (plus proche voisin exact) → `v/255` écrit dans `Bgra8Unorm`
  (non sRGB, espace `Srgb`) : pas d'échantillonneur, pas de filtrage, pas de second gamma, pas
  de mélange, pas de MSAA, pas de dithering. Fond = octet 188 (`NEUTRAL_FILL_SRGB8`).
- Échelle par défaut : plus grand entier S tel que 416·S + 32 ≤ largeur et 224·S + 32 ≤ hauteur
  (7 sur 3200 × 2000, 4 sur 1920 × 1080) ; réductible (`--scale`, curseur).
- Bandeau d'informations : uniquement dans la marge inférieure, au moins deux macro-cellules
  sous le canvas ; jamais sur les motifs.
- Le GPU de rendu est celui qui pilote la sortie (identifiants PCI du chemin d'adaptateur
  QueryDisplayConfig comparés à `AdapterInfo.vendor/device`) ; repli sur tout GPU compatible.
- La boucle de rendu ne bloque jamais sur la génération : retrait non bloquant de
  `FramePipeline` ; si rien n'est prêt, l'image précédente est re-présentée (état prolongé).

## 2. Commandes exactes

```sh
cd D:/dev/VORQALUX/VORQALUX_V3 && source tools/env.sh && export CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/desktop
cargo clippy -p vorqalux-tx --all-targets          # 0 avertissement
cargo test -p vorqalux-tx                          # 14 unitaires + 6 intégration, 1 ignoré
cargo test -p vorqalux-tx --test cli -- --ignored  # auto-test réel sur chaque écran (B+H+V+D et B)
cargo test --workspace                             # 421 réussis, 0 échec, 13 ignorés (2026-12-02 ~14:45)
cargo build --release -p vorqalux-tx
EXE=releases/tx-windows/0.1.0/vorqalux-tx.exe
$EXE displays
$EXE selftest D:/dev/VORQALUX/work/desktop/sample_1MiB.bin --display 1 --lanes bhvd --captures 3 --save DIR --report r.json
$EXE send D:/dev/VORQALUX/work/desktop/sample_64MiB.bin --display 1 --seconds 30 --report m.json
```

Fichiers de test : `sample_1MiB.bin` (1 Mio aléatoire, C=4, K=1025, R=257) et
`sample_64MiB.bin` (64 Mio aléatoire, C=256, K=1025, R=257), sous `D:/dev/VORQALUX/work/desktop/`
(le second a été supprimé après les mesures).

Livrable : `releases/tx-windows/0.1.0/vorqalux-tx.exe` (13 049 344 octets,
SHA-256 `5478e268aa2e0640699fa031f773850eb62b07b4a6d326b7f8a04342b37bfb28`), `SHA256SUMS.txt`,
`README.md`. Toutes les mesures des sections 4 et 5 ont été faites avec CE binaire, sauf mention.

## 3. Écrans du poste (`vorqalux-tx displays`)

| Index | Écran | Physique | Position | Échelle Windows | Fréquence (QueryDisplayConfig) | GPU de sortie | État couleur |
|---|---|---|---|---|---|---|---|
| 0 | PL2792H (`\\.\DISPLAY5`) | 1920 × 1080 | (639, −1080) | 100 % | **74,973 Hz** (winit : 75) | NVIDIA 10DE:28A0 | couleur avancée inactive, gamut étendu imposé (gestion auto. des couleurs) |
| 1 | interne (`\\.\DISPLAY1`), principal | 3200 × 2000 | (0, 0) | 200 % | 119,99988 Hz | Intel 8086:A788 | **HDR actif** (couleur avancée active sans gamut imposé ; confirmé par DXGI `ColorSpace` via wgpu) |

VRR : la valeur `VRROptimizeEnable` est absente de `HKCU\…\DirectX\UserGpuPreferences`
(« non défini », fréquence variable non vérifiée) ; cadence mesurée affichée et avertissement
si l'écart dépasse 2 %. L'écran externe tourne à 74,973 Hz, pas à 60 Hz.

## 4. Auto-test de rendu réel (capture d'écran + démodulation)

Méthode : diffusion 1,5 s, puis pour chaque capture : gel de l'état (au moins 4 présentations
identiques), capture GDI `BitBlt` du rectangle physique de l'écran, reprise ; après l'arrêt,
comparaison de TOUT l'écran (canvas + fond 0,5 ; seul le bandeau d'informations, rectangle
connu hors canvas, est exclu) avec `Modulator::write_gray`, tolérance 0 ; démodulation de la
capture (canal G) par `Demodulator::decode_capture` ; chaque paquet CRC valide est comparé au
mot de 96 octets émis dans la même tuile et la même voie.

| Écran | Voies | Échelle | Captures | Pixels comparés / canvas | Écarts | Paquets valides = émis | Résultat |
|---|---|---|---|---|---|---|---|
| 1 (3200×2000, Intel, HDR actif) | B+H+V+D | 7 | 3 | 5 939 904 / 4 566 016 | 0 | 72/72, 72/72, 72/72 (0 étranger, 0 correction RS) | RÉUSSI |
| 1 | B | 7 | 3 | idem | 0 | 18/18 × 3 | RÉUSSI |
| 1 | B+H+V+D, `--slow` | 5 | 2 | 5 721 920 / 2 329 600 | 0 | 72/72 × 2 | RÉUSSI |
| 0 (1920×1080, NVIDIA) | B+H+V+D | 4 | 3 | 1 965 440 / 1 490 944 | 0 | 72/72 × 3 | RÉUSSI |
| 0 | B | 4 | 3 | idem | 0 | 18/18 × 3 | RÉUSSI |
| 0 | B+H+V+D | 2 | 2 | 1 879 744 / 372 736 | 0 | 72/72 × 2 | RÉUSSI |

Dans toutes les captures : écart maximal 0, aucun pixel non gris (B = G = R), écran verrouillé
par les 4 marqueurs, résidu de reprojection 0,000 px, macro-cellule mesurée 14,00 px (échelle 7)
et 8,00 px (échelle 4) ; états distincts d'une capture à l'autre (le carrousel avance). Durée
d'une capture GDI : 26–84 ms. Le test `hardware_selftest_every_display` (binaire de
développement, 2 captures, les deux écrans, les deux jeux de voies) a aussi réussi.

Aucun écart n'a été trouvé, donc aucune correction de gamma / DPI / filtrage n'a été
nécessaire ; la même exactitude est vérifiée hors écran par le test
`gpu::tests::offscreen_matches_cpu_blit_exactly` (3200×2000 S7, 1920×1080 S4 et S3, 1000×700 S2,
cibles `Bgra8Unorm` et `Rgba8Unorm`).

Portée de la preuve : la capture GDI lit l'image composée par Windows (DWM). Elle prouve que les
octets émis arrivent intacts dans le tampon d'image du bureau. Elle ne voit PAS ce qui se passe
après : sur l'écran interne le HDR est actif, Windows convertit donc l'image SDR pour la dalle
(niveau de blanc SDR) ; sur l'écran externe la gestion automatique des couleurs est imposée.
Les niveaux lumineux réellement émis diffèrent des octets sRGB : c'est au récepteur d'estimer la
LUT (étalons), et l'interface recommande de désactiver le HDR.

Pendant l'auto-test, chaque capture GDI fait manquer quelques rafraîchissements (1 à 10 par
exécution de 3 captures) : la capture force une composition DWM. Sans capture (section 5), ces
retards disparaissent presque entièrement.

## 5. Mesures de diffusion (30 à 40 s, sans capture)

Méthode : `send --seconds 30` (ou 40) ; présentation = tampon d'échange remis à `queue.present` ;
cadence mesurée = intervalles entre libérations successives du tampon (Fifo,
`desired_maximum_frame_latency = 1`), PAS un horodatage matériel de présentation (wgpu
n'expose pas les statistiques DXGI) ; « en retard » = intervalle > 1,5 période nominale ;
CPU = `GetProcessTimes` (tous les threads du processus) entre le début et la fin de la
diffusion. B+H+V+D, cadence normale, bandeau actif.

| Écran / GPU | Nominale | Présentations | Moyenne mesurée | En retard (refr. manqués) | Intervalle p50 / p99 / p99,9 / max | Paquets B / H (=V=D) | CPU |
|---|---|---|---|---|---|---|---|
| 1 interne / Intel (binaire livré) | 119,99988 Hz, tenues 12/6 | 3600 | 119,936 Hz | 2 (2) | 8,33 / 8,58 / 9,38 / 19,44 ms | 5400 / 10 800 | 1,39 s (4,6 % d'un cœur) |
| 1 interne / Intel (essai antérieur, même chemin de rendu) | idem | 3581 | 119,316 Hz | 23 (23) | 8,33 / 11,18 / 14,58 / 19,34 ms | 5382 / 10 746 | 0,20 s (0,7 %) |
| 1 interne / Intel (binaire livré, **40 s**, changements de bloc H/V/D inclus) | idem | 4782 | 119,505 Hz | 20 (20) | 8,33 / 9,18 / 16,73 / 18,91 ms | 7182 / 14 346 | 5,16 s (12,9 %) |
| 0 externe / NVIDIA (binaire livré) | 74,973 Hz, tenues 7/4 | 2250 | 74,945 Hz | 1 (1) | 13,33 / 13,63 / 13,93 / 26,31 ms | 5796 / 10 134 | 2,36 s (7,9 %) |
| 0 externe / NVIDIA (essai antérieur) | idem | 2249 | 74,934 Hz | 2 (2) | 13,33 / 15,58 / 19,53 / 26,48 ms | 5796 / 10 134 | 3,70 s (12,3 %) |
| 0 externe / **Intel** (copie entre GPU, avant sélection du GPU de sortie) | idem | 2188 | 72,878 Hz | 60 (63) | 13,33 / 26,78 / 39,63 / 40,38 ms | 5634 / 9846 | 1,89 s (6,3 %) |

Constats :
- Aucune présentation logique non préparée (`pipeline_underflows` = 0 partout) : le pré-calcul
  ne bloque jamais le rendu. Une visite de bloc dure ≈ 10 940 slots, soit ≈ 30,4 s sur H/V/D à
  120 Hz : les essais de 30 s n'en contiennent pas ; l'essai de 40 s contient le passage des
  blocs 64/128/192 aux blocs 65/129/193 (relecture 256 Kio + Merkle + encodeur RaptorQ) sans
  aucune présentation non préparée.
- Nombre de paquets = mises à jour × 18 exactement (ex. 120 Hz, 30 s : B 300 × 18 = 5400,
  H 600 × 18 = 10 800 ; 40 s : B 399 × 18 = 7182, H 797 × 18 = 14 346) : aucun paquet sauté.
- Le rendu par le GPU qui ne pilote pas la sortie (Intel → sortie NVIDIA) coûte 60 retards en
  30 s et −2,8 % de cadence ; d'où la sélection du GPU par identifiants PCI (1–2 retards / 30 s).
- La variabilité entre essais sur l'écran interne (2, 20 et 23 retards ; CPU de 0,7 % à 12,9 %
  d'un cœur) n'est pas expliquée par le programme ; l'utilisateur travaillait sur la machine et le HDR impose une composition DWM.
- Mesure à 60 Hz : NOT RUN (aucun écran à 60 Hz : l'externe est configuré à 74,973 Hz ; voir
  open issues pour la procédure).

## 6. Interface graphique : vérifications faites

Lancement réel de `vorqalux-tx gui FICHIER`, pilotage par messages clavier postés à la fenêtre
(Tab / Espace), captures de la fenêtre seule par `PrintWindow` (outils de test dans
`D:/dev/VORQALUX/work/desktop/tools/`, non livrés) :

- préparation en fond affichée (nom, chemin, taille, SHA-256, racine Merkle, manifest_id abrégé,
  C/K/R, durée), cycles théoriques par voie (64 Mio à 120 Hz : B 4 h 19 min, H/V/D 2 h 09 min ;
  manifeste complet 0,7 s sur B, 0,4 s sur H/V/D) ;
- avertissements HDR, VRR non vérifiée, scintillement ; bouton Démarrer inactif tant que
  l'avertissement n'est pas coché ;
- Démarrer → plein écran ; Espace → « En pause (état figé à l'écran) » ; Espace → reprise ;
  Échap → sortie du plein écran, session rendue, « reprend le carrousel là où il s'était
  arrêté ».

Sortie console : `vorqalux-tx displays` lancé par `cmd /c` dans une vraie console Windows
(masquée) écrit bien dans cette console (lecture du tampon d'écran) ; sous Git Bash, les tubes
hérités sont utilisés tels quels (tests d'intégration).

## 7. Limites

- Cadence mesurée côté soumission (voir §5), pas d'horodatage matériel de présentation.
- Le plein écran est « sans bordure » (pas exclusif) : le passage en « independent flip » par
  DWM n'est pas vérifiable par l'application ; le HDR actif l'empêche probablement.
- Détection HDR : QueryDisplayConfig (tous écrans) et DXGI (écran de diffusion). Fréquence
  variable : seulement le réglage utilisateur DirectX et l'écart de cadence mesuré ; le mode
  « fréquence dynamique » des portables n'a pas d'API publique (non vérifié).
- L'état de reprise du carrousel est conservé en mémoire (même session de l'application),
  pas sur disque ; pas d'option de luminosité ; pas de profil P1.
- `Cargo.lock` : les paquets wasm-bindgen (cible wasm uniquement) ont été fixés à
  wasm-bindgen 0.2.128 / js-sys 0.3.105 / web-sys 0.3.105 / wasm-bindgen-futures 0.4.78, car
  wasm-bindgen-futures ≥ 0.4.79 déclare `tokio` (emscripten + cfg instable), ce que le test
  statique T06 de la CLI refuse. Un `cargo update` non ciblé le réintroduirait.
- Aucune réception caméra réelle n'a été faite avec cet émetteur (application Android hors de
  ce lot).

## 8. Addendum du 2026-12-02 (vérification indépendante après le lot)

Défauts constatés en relançant l'auto-test pendant que l'utilisateur travaillait sur la machine,
et corrigés dans le binaire livré :

- **Fenêtre de diffusion masquée.** Sur l'écran externe, la fenêtre plein écran s'ouvrait
  derrière la fenêtre active d'une autre application (verrou de premier plan de Windows) :
  auto-test ÉCHEC, 1 962 997 pixels différents sur 1 965 440, 0/72 paquets. Elle est désormais
  placée « toujours au premier plan » (`VQ_NO_TOPMOST=1` pour désactiver).
- **Chaîne d'échange refusée.** Demandé à la création de la fenêtre, le niveau « toujours au
  premier plan » fait échouer `CreateSwapChainForHwnd` (DXGI_ERROR_INVALID_CALL) sur les deux
  GPU. Il est donc appliqué après la configuration de la surface.
- **Fenêtre impossible à fermer.** L'erreur de validation wgpu faisait paniquer le thread de
  rendu, et la fenêtre plein écran restait ouverte sans traitement de Échap (constaté par
  l'utilisateur, processus tués à la main). Les paniques du thread de rendu sont maintenant
  rattrapées, les erreurs wgpu non capturées converties en fin de diffusion en erreur : la
  fenêtre se ferme et le code de sortie est non nul. Les messages `log::error!` de wgpu sont
  recopiés sur la sortie d'erreur (`VQ_LOG=warn|info|debug` pour plus de détail).

Revalidation du binaire livré (auto-test B+H+V+D, 3 captures par écran) : écran interne
3200×2000 et écran externe 1920×1080, 0 écart, 72/72 paquets identiques aux mots émis.
Le chemin « panique → fermeture » a été observé sur matériel (les deux essais refusés par DXGI
se sont terminés seuls avec le code 1) ; il n'a pas de test automatique, faute de GPU en CI.

