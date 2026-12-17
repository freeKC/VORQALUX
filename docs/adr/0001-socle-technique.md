# ADR 0001 : Socle technique et organisation du dépôt

Date : 2026-12-02 ; Statut : accepté

## Contexte

Le kit propose un cœur Rust partagé, un émetteur Windows wgpu/egui et un récepteur Android
Kotlin/Compose/Camera2 relié au cœur par JNI. L'environnement de développement a été inspecté avant
tout choix (voir `STATUS.md`).

## Décision

- **Cœur en Rust stable** (1.100.1), un workspace Cargo à la racine, une crate par responsabilité
  (`docs/ARCHITECTURE.md`). `unsafe` interdit hors de la crate FFI.
- **Le kit reste à la racine, inchangé.** Ses empreintes (`SHA256SUMS.txt`) sont revérifiables à tout
  moment ; `.gitattributes` désactive toute conversion de fins de ligne pour ne pas les altérer.
  Mise à jour du 2026-12-17 : le kit a été déplacé d'un bloc, sans retouche, sous `docs/spec/`
  (`docs/spec/SHA256SUMS.txt`, chemins relatifs inchangés).
- **Chaîne d'outils installée hors du PATH système**, dans `D:\dev\VORQALUX\.toolchain` (rustup, cargo,
  cache Gradle), car le volume `C:` est presque plein. `tools/env.sh` reconstitue l'environnement.
- **Oracles Python conservés comme référence indépendante** ; toute fixture du kit est rejouée par les
  tests Rust.
- **Binaires livrés dans `releases/<composant>/<version>/`** avec empreintes et rapport de tests.

## Conséquences

Un poste neuf doit installer Rust, le NDK Android et un JDK 17 avant de construire ; les versions
exactes sont consignées dans `STATUS.md`. Les dépendances sont épinglées par `Cargo.lock`.
