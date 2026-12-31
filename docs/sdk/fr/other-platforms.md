# Autres plateformes

Rien sur cette page ne s'installe. Elle dit, pour chaque plateforme sur laquelle on nous
interroge, sur quoi elle reposera et ce qui reste inconnu, pour que vous puissiez prévoir.

[Vue d'ensemble](index.md) · [Rust](rust.md) · [C et C++](c-cpp.md) · [Android](android.md) ·
[Web](web.md) · Autres plateformes · [Protocole](protocol.md) · [Référence](reference.md)

| Pile | Émission | Réception | Reposera sur |
|---|---|---|---|
| Swift (iOS, iPadOS, macOS) | Visé | Visé | l'interface C, livrée en XCFramework pour Swift Package Manager |
| Meta Quest 3 | Visé | Visé | le SDK Android, si une application peut lire les caméras du casque |
| .NET (C#) | Visé | Visé | l'interface C, par P/Invoke |
| Python | Visé | Visé | l'interface C (ctypes ou cffi), ou l'API Rust |
| Dart / Flutter | Pas visé | Pas visé | `dart:ffi` sur l'interface C, seulement si quelqu'un en a besoin |

Tout le tableau repose sur l'interface C ([c-cpp.md](c-cpp.md)), expérimentale, essayée sous
Windows, sous Linux et sur un Mac Intel, publiée en archives pour ces trois systèmes
(`capi-v3.4.0`), et employée par l'application iPhone (ABI 3.2 depuis sa version 0.3.3), ou sur le SDK Android,
expérimental lui aussi, publié en 0.1.0 sur Maven Central.

## Apple

Une liaison Swift publique envelopperait l'interface C. Elle n'existe pas encore : l'application
iPhone du dépôt (`apps/ios`) appelle l'interface C par une couche Swift qui lui est propre. Elle a
été essayée sur un iPhone par TestFlight, le canal d'essai d'Apple ; elle est sur l'App Store
depuis le 2026-12-18, en version 0.3.3 depuis le 2026-12-24.

Deux bibliothèques statiques Rust ne peuvent pas être liées telles quelles dans un même binaire,
car chacune emporte sa copie de la bibliothèque standard de Rust ; c'est une contrainte de Rust,
valable sur tout système, et iOS accepte aussi des frameworks dynamiques. Pour l'application
iPhone, `tools/build-ios-libs.sh` pré-lie chaque bibliothèque en un seul objet où seuls les
symboles `vqrx_` ou `vqtx_` restent visibles, puis réunit les deux en une bibliothèque statique.
L'interface C ne livre pas encore cette bibliothèque combinée hors de l'application. L'application
lit la caméra par AVFoundation et ne passe que le plan Y à la réception ; les formats de pixels
livrés par chaque modèle d'iPhone n'ont pas été relevés. L'émission dessine depuis une boucle
`CADisplayLink` avec Metal. Une extension de partage ne peut ni employer la caméra ni durer
longtemps : les deux sens vivent dans l'application.

Les crates Rust ont été compilées pour l'iPhone (arm64) sur un Mac de la chaîne Codemagic. Pour
macOS, elles ont été compilées et essayées sur un Mac Intel sous macOS 10.15 (TEST, 2026-12-24),
interface C comprise. Elles ont aussi été compilées pour Apple Silicon dans l'application de bureau,
sans jamais tourner sur un tel Mac. Aucune liaison Swift n'a été construite pour macOS.
L'application macOS (0.3.5) envoie seulement, par `vorqalux-tx`. L'interface C a une
[archive](c-cpp.md#télécharger-une-archive) pour Mac Intel ; il n'y en a pas pour Apple Silicon.

## Meta Quest 3

Le casque tourne sous Android : le chemin passe par le SDK Kotlin. Recevoir suppose qu'une
application puisse lire les images des caméras du casque, ce que personne ici n'a vérifié. Aucun
casque n'a été essayé.

## .NET et Python

Pour .NET, les déclarations P/Invoke peuvent être engendrées depuis `vorqalux.h`, puis relues à la
main : le générateur habituel saute sans prévenir ce qu'il ne sait pas traduire. Pour Python,
ctypes suffit face à l'interface C. Le premier usage que le projet voit à Python est un programme
qui fait tourner les essais de conformité, à côté des oracles décrits dans
[protocol.md](protocol.md).

## Règle commune

Une liaison enveloppe le même moteur Rust et ne réimplémente jamais le protocole. Avant d'être
publiée, elle doit décoder le même matériel d'essai que l'API Rust, avec des résultats identiques.

Ce matériel est un corpus commun de trois réceptions simulées, avec une référence figée
([`crates/capi/README.md`](../../../crates/capi/README.md), « Corpus commun »). Au 2026-12-28, sur un
PC Windows, l'interface C, le SDK Kotlin sur la JVM et le module WebAssembly de réception, sous Node,
rendent exactement les empreintes de décodage de Rust. La liaison Swift de l'application iPhone, .NET
et Python n'y sont pas.
