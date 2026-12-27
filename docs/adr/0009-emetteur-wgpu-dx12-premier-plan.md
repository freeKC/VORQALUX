# ADR 0009 : Émetteur Windows en wgpu/DX12, VSync Fifo, fenêtre « toujours au premier plan » appliquée après la chaîne d'échange

Date : 2026-12-02 ; Statut : accepté (avec point ouvert, voir « Conséquences »)

## Contexte

DOSSIER §2 et §9 : émetteur Rust + wgpu/winit + egui ; plein écran sur l'écran choisi, résolution
native, SDR ; VSync ; texture nearest-neighbor, jamais de double gamma ; 2 à 4 états préparés au
maximum ; compteur de présentations réellement affichées ; si une cadence est manquée, prolonger
un état sans sauter de paquet ; désactiver l'économie d'écran pendant la diffusion ; Échap arrête ;
aucune superposition sur les motifs. Le premier essai sur la machine de développement a montré que
la fenêtre plein écran pouvait s'ouvrir **derrière** la fenêtre active d'une autre application
(verrou de premier plan de Windows), et qu'une panique du thread de rendu laissait une fenêtre
plein écran impossible à fermer (`research/reports/M3_desktop.md` §8).

## Décision

Binaire `vorqalux-tx` (`apps/desktop`), sous-système Windows.

1. **Pile graphique** : wgpu **= 30.0.2** limité au backend **DX12** (`wgpu::Backends::DX12`,
   fonctionnalités `std`, `parking_lot`, `dx12` et `wgsl`, sans fonctionnalités par défaut ;
   `apps/desktop/src/app.rs`,
   `apps/desktop/Cargo.toml`), winit = 0.30.13, egui/egui-winit/egui-wgpu = 0.38.0 pour la fenêtre
   de contrôle. Le GPU de rendu est celui qui pilote la sortie (identifiants PCI de
   QueryDisplayConfig comparés à `AdapterInfo`), avec repli sur tout GPU compatible.
   Ajout du 2026-12-24 (IND-I2-41) : sous Linux (application livrée à partir de la 0.3.4), le
   moteur demandé est **Vulkan** (`apps/desktop/src/system_absent.rs`) ; Windows garde DX12 seul.
   Même jour (IND-I2-46) : sous macOS (application livrée à partir de la 0.3.4), le moteur demandé est **Metal**.
2. **Fenêtre de diffusion** : `Fullscreen::Borderless(Some(moniteur))`, sans décoration, créée
   sur le thread principal ; le thread de rendu exige que sa taille soit **exactement** la
   résolution physique de l'écran (attente ≤ 3 s, sinon erreur : protection contre la
   virtualisation DPI).
3. **Chemin optique exact** (`apps/desktop/src/gpu.rs`) : octets sRGB du modulateur → texture
   `R8Uint` → `textureLoad` au plus proche voisin entier → cible 8 bits **non sRGB**
   (`Bgra8Unorm` ou `Rgba8Unorm`, espace `Srgb`) : pas d'échantillonneur, pas de filtrage, pas de
   second gamma, pas de mélange, pas de MSAA.
4. **Présentation** : `PresentMode::Fifo` (VSync), `desired_maximum_frame_latency = 1` ;
   `FramePipeline` de `vq-sched` pré-calcule au plus 4 états (`PIPELINE_DEPTH`) sur un autre
   thread ; retrait **non bloquant**, l'image précédente est re-présentée si rien n'est prêt.
   La cadence mesurée est celle des libérations du tampon d'échange, pas un horodatage matériel
   (wgpu n'expose pas les statistiques DXGI).
5. **Premier plan** (`apps/desktop/src/broadcast.rs`, `render_thread`) : après
   `surface.configure(...)` et la vérification qu'aucune erreur wgpu n'a été levée,
   `window.set_window_level(WindowLevel::AlwaysOnTop)` puis `window.focus_window()`. Désactivable
   par la variable d'environnement `VQ_NO_TOPMOST`. Demandé dès la création de la fenêtre, ce
   niveau faisait échouer `CreateSwapChainForHwnd` (`DXGI_ERROR_INVALID_CALL`) sur les deux GPU de
   la machine de test (`research/reports/M3_desktop.md` §8).
6. **Fermeture garantie en cas d'erreur graphique** : le thread `vq-tx-render` s'exécute sous
   `catch_unwind` ; une panique devient un bilan d'erreur et `on_end` (réveil de la boucle
   d'événements, destruction de la fenêtre sur le thread principal) est **toujours** appelé. Les
   erreurs wgpu non capturées sont interceptées par `device.on_uncaptured_error` et converties en
   fin de diffusion en erreur (code de sortie non nul en CLI).
7. **Contrôles** : Échap ou fermeture de la fenêtre de diffusion → `Command::Stop` ; Espace →
   pause (si activé) ; `SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED |
   ES_SYSTEM_REQUIRED)` pendant la diffusion (`apps/desktop/src/win32.rs`). La fenêtre de
   contrôle egui utilise `PresentMode::AutoNoVsync`.

## Alternatives examinées

| Option | Raison du rejet ou statut |
|---|---|
| Niveau « toujours au premier plan » à la création de la fenêtre | Rejeté : DXGI refuse la chaîne d'échange (constat matériel, `M3_desktop.md` §8). |
| Pas de premier plan (comportement initial) | Rejeté : auto-test en échec, 1 962 997 pixels différents sur 1 965 440, 0/72 paquets, fenêtre masquée (`M3_desktop.md` §8). Reste disponible via `VQ_NO_TOPMOST`. |
| Plein écran exclusif (`Fullscreen::Exclusive`) | Non retenu ; le passage en « independent flip » du plein écran sans bordure n'est pas vérifiable par l'application (`M3_desktop.md` §7). Aucune mesure comparative. |
| Backends Vulkan / GL / multi-backend | Désactivés pour réduire les dépendances et la surface d'essai ; NON ÉVALUÉS. |
| Échantillonneur `Nearest` sur texture `R8Unorm` | Écarté au profit de `textureLoad` sur `R8Uint` (entiers, aucun filtrage possible) ; l'exactitude est vérifiée par `gpu::tests::offscreen_matches_cpu_blit_exactly`. |
| Rendu par le GPU intégré quel que soit l'écran | Rejeté : sur l'écran externe piloté par le GPU NVIDIA, la copie entre GPU coûtait 60 présentations en retard sur 30 s contre 1 à 2 (`M3_desktop.md` §5). |

## Écarts au DOSSIER

- Pas d'horodatage matériel de présentation (DOSSIER §9 « si l'API le permet ») : cadence mesurée
  côté soumission, distinction affichée.
- Pas d'option de luminosité ni de profil P1 ; état de reprise du carrousel conservé en mémoire
  seulement, pas sur disque (`M3_desktop.md` §7).
- Mesure à 60 Hz : NOT RUN (écrans à 119,99988 Hz et 74,973 Hz sur la machine de test).
- La capture GDI de l'auto-test prouve les octets dans le tampon composé par DWM, pas la lumière
  émise (HDR actif sur l'écran interne, gestion automatique des couleurs sur l'externe).

## Preuves

- `apps/desktop/src/gpu.rs` : `offscreen_matches_cpu_blit_exactly` (hors écran).
- `research/reports/M3_desktop.md` §4 (auto-test réel, 0 écart, 72/72 paquets) et §8 (revalidation
  après ajout du premier plan) : exécutions antérieures, **non rejouées** pour cet ADR
  (`vorqalux-tx` n'est pas exécuté par cet agent).
- Le chemin « panique → fermeture » a été observé sur matériel (deux essais refusés par DXGI
  terminés seuls, code 1) mais **n'a pas de test automatique** (`M3_desktop.md` §8).

## Conséquences

- La fenêtre de diffusion couvre tout l'écran choisi au-dessus de toutes les autres fenêtres,
  jusqu'à Échap, fermeture, fin de durée (`--seconds`) ou erreur. Sur une machine où
  l'utilisateur travaille, c'est intrusif : ne jamais lancer `send`, `selftest` ou `gui` sans
  l'accord de l'utilisateur.
- **Point ouvert (risque identifié par lecture du code, non reproduit par un agent, non
  testé)** : Échap et la fermeture de la fenêtre de diffusion envoient seulement
  `Command::Stop` (`apps/desktop/src/app.rs` l. 491, 500), que le thread de rendu ne lit
  qu'entre deux itérations (`commands.try_recv()`, `apps/desktop/src/broadcast.rs` l. 602). S'il
  reste bloqué dans un appel du pilote (`get_current_texture` en Fifo, présentation, création de
  périphérique), `on_end` n'est jamais appelé (`broadcast.rs` l. 329) : pas de
  `UserEvent::BroadcastEnded`, donc `finish_broadcast` (appelé seulement sur cet événement,
  `app.rs` l. 474) n'est jamais exécuté et la fenêtre plein écran, toujours au premier plan
  (`broadcast.rs` l. 507), n'est jamais détruite, bien que la boucle d'événements reste
  réactive. Si l'application sort ensuite (fermeture de la fenêtre de contrôle →
  `event_loop.exit()`, `app.rs` l. 512-516), `exiting` (`app.rs` l. 565-578) attend ce thread par
  `join()` sans délai maximal (l. 570), et le thread principal se bloque (« ne répond pas »). Le
  `join()` du thread de rendu dans `finish_broadcast` (l. 226) n'attend, lui, qu'un thread qui a
  déjà appelé `on_end` ; mais `finish_broadcast` fait en plus un `join()` sans borne du thread
  d'auto-test (l. 229), comme `exiting` (l. 576). `catch_unwind` et `on_uncaptured_error`
  couvrent les paniques et erreurs wgpu, **pas un blocage**. Un symptôme correspondant (« la
  dernière fenêtre de vorqalux semble planter et ne veut pas se fermer ») a été signalé par
  l'utilisateur le 2026-12-02 ; la fenêtre, la version et la cause ne sont pas établies. Pistes à
  évaluer par l'équipe de l'émetteur : attente bornée du thread de rendu, masquage ou retrait du
  niveau « premier plan » avant l'attente, journalisation de la phase où le thread de rendu se
  trouve.
- `VQ_NO_TOPMOST` reste le contournement manuel si le premier plan pose problème.
