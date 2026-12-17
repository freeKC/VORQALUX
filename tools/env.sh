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
    ;;
esac
