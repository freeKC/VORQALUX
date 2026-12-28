#!/usr/bin/env bash
# Conteneur Debian 11 (glibc 2.31) des constructions Linux, commun à tools/build-linux-packages.sh
# (application) et à tools/build-capi-archive.sh --conteneur (interface C). À sourcer, jamais lancé seul.
#
# Le script qui l'emploie fournit les fonctions `echec` et `dire`. Il lit dans l'environnement :
#   PODMAN   commande podman, options comprises (par défaut « podman ») ;
#   RESEAU   mode réseau pour fabriquer les images (par défaut celui de podman).
# Seule la fabrication des images emploie le réseau ; en_conteneur n'en a jamais.
# shellcheck disable=SC2034,SC2154

# Image de base : version amd64, désignée par son empreinte.
BASE_CONSTRUCTION="docker.io/library/debian:11-slim@sha256:70509c95d1857a3704c0a5d92ee2e0adac95f612a9386889d70760bfd7c1ebba"
IMAGE_CONSTRUCTION=vorqalux-construction
# Sa glibc : ce qui y est construit ne doit rien demander de plus récent.
GLIBC_MAX=2.31

read -r -a podman <<< "${PODMAN:-podman}"
reseau=(); [ -z "${RESEAU:-}" ] || reseau=(--network "$RESEAU")

# Images : base désignée par son empreinte, paquets de l'archive datée que l'image cite elle-même.
image() { # nom, base, commande qui choisit l'archive datée, paquets
  dire "image $1"
  "${podman[@]}" build -q "${reseau[@]}" -t "localhost/$1" - << FIN || echec "image $1"
FROM $2
RUN $3 \\
 && echo 'Acquire::Check-Valid-Until "false";' > /etc/apt/apt.conf.d/90date \\
 && apt-get update -q && DEBIAN_FRONTEND=noninteractive apt-get install -y -q --no-install-recommends $4 \\
 && rm -rf /var/lib/apt/lists/* /var/cache/apt/archives/*.deb
FIN
}
image_construction() {
  image "$IMAGE_CONSTRUCTION" "$BASE_CONSTRUCTION" \
    "sed -i -e 's/^deb /#deb /' -e 's/^# deb http/deb http/' /etc/apt/sources.list && grep -q '^deb http://snapshot' /etc/apt/sources.list" \
    "gcc libc6-dev binutils dpkg-dev"
}

# Commande dans un conteneur neuf, sans réseau : dépôt, registre cargo et chaîne Rust en lecture seule,
# dossier de travail en écriture. Variables du script : depot, cargo_home, chaine, travail.
en_conteneur() { # options de podman run, image, commande
  "${podman[@]}" run --rm --network none --log-driver=none --security-opt label=disable \
    -v "$depot:/depot:ro" -v "$cargo_home/registry:/cargo/registry:ro" -v "$chaine:/chaine:ro" \
    -v "$travail:/travail" "$@"
}
