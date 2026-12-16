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

Tout le tableau repose sur l'interface C ([c-cpp.md](c-cpp.md)), expérimentale et construite sous
Windows seulement pour l'instant, ou sur le SDK Android, encore un premier jet.

## Apple

Une liaison Swift envelopperait l'interface C. Deux bibliothèques statiques Rust ne peuvent pas être
liées dans un même binaire, car chacune emporte sa copie de la bibliothèque standard de Rust ;
c'est une contrainte de Rust, valable sur tout système, et iOS accepte aussi des frameworks
dynamiques. Une application liée statiquement qui envoie et reçoit a donc besoin d'une seule
bibliothèque combinée, que l'interface C ne produit pas encore. Sous iOS, une image de caméra viendrait de `AVCaptureVideoDataOutput` et la liaison en
passerait le plan Y ; les formats de pixels livrés par chaque appareil n'ont pas été vérifiés.
L'émission dessinerait depuis une boucle `CADisplayLink` avec Metal. Une extension de partage ne
peut ni employer la caméra ni durer longtemps : les deux sens vivraient dans l'application.

Les crates Rust n'ont jamais été compilées sur un Mac.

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
