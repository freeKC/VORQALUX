#!/usr/bin/env bash
# Environnement de build VORQALUX (Git Bash). À sourcer : `source tools/env.sh`
# Rust est installé hors PATH système, sur D: (C: est presque plein).
# Hors Windows (Linux, macOS), rien n'est imposé : l'environnement du système est gardé tel quel.
case "$(uname -s 2> /dev/null)" in
  MINGW*|MSYS*|CYGWIN*)
export RUSTUP_HOME='D:\dev\VORQALUX\.toolchain\rustup'
export CARGO_HOME='D:\dev\VORQALUX\.toolchain\cargo'
export PATH="/d/dev/VORQALUX/.toolchain/cargo/bin:$PATH"
export JAVA_HOME='C:\Program Files\Microsoft\jdk-17.0.17.10-hotspot'
export ANDROID_HOME="${ANDROID_HOME:-$LOCALAPPDATA\Android\Sdk}"
export ANDROID_NDK_HOME="$ANDROID_HOME\ndk\29.0.14033849"
# Cache Gradle sur D: (AGP, Kotlin et Compose pèsent plus d'un gigaoctet).
export GRADLE_USER_HOME='D:\dev\VORQALUX\.toolchain\gradle'
# Répertoire de build unique hors du dépôt (surchargeable par agent pour éviter les verrous).
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-D:/dev/VORQALUX/.target/main}"
# Dossier de base lu par quelques essais seulement (IND-I1-34, crates/testsupport/dossier_essais.rs) :
# aides communes des essais de vq-ffi et deux essais de vorqalux-rx (sous-dossier ffi-tests), les
# trois essais de volume ignorés par défaut, et research/lab/tools/test_seance.py. Les autres
# essais écrivent ailleurs (dossier de construction, dossier temporaire du système). Sur D:, comme
# avant la règle, parce que C: a manqué de place (essais de volume : 1 Gio et plus) : chaque essai
# qui la lit y garde son chemin d'avant (ffi-tests, work/lab/tmp-tests-seance du labo, volume).
export VQ_TEST_TMP="${VQ_TEST_TMP:-D:/dev/VORQALUX/work}"
    ;;
esac
