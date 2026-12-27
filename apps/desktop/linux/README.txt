VORQALUX @VERSION@ (Linux, x86_64)

VORQALUX transfère un fichier par la lumière : un écran l'affiche, une caméra le lit.
VORQALUX transfers a file by light: a screen shows it, a camera reads it.
https://vorqalux.com


FRANÇAIS

Lancer sans installer, depuis ce dossier :
    ./bin/vorqalux

Installer pour l'utilisateur courant (menu des applications compris) :
    mkdir -p ~/.local
    cp -r bin share ~/.local/
L'entrée de menu lance « vorqalux » : ~/.local/bin doit être dans le PATH de la session. Sinon,
y écrire le chemin complet :
    sed -i "s#^Exec=vorqalux#Exec=$HOME/.local/bin/vorqalux#" \
        ~/.local/share/applications/com.vorqalux.app.desktop

Mettre à jour : fermer VORQALUX, retirer l'ancienne version, puis installer la nouvelle.

Retirer (les fichiers reçus, dans VORQALUX sous le dossier des téléchargements, et les données de
l'application, dans ~/.local/share/vorqalux, restent) :
    rm ~/.local/bin/vorqalux
    rm ~/.local/share/applications/com.vorqalux.app.desktop
    rm ~/.local/share/man/man1/vorqalux.1
    rm ~/.local/share/icons/hicolor/*/apps/com.vorqalux.app.png

Il faut :
  - la bibliothèque C du système (glibc) @GLIBC@ ou plus récente ;
  - un pilote Vulkan pour la carte graphique (Mesa, ou celui du fabricant) ;
  - libgcc_s, libvulkan, libX11, libX11-xcb, libxcb, libXcursor, libXi, libxkbcommon,
    libxkbcommon-x11 et libdbus-1 ;
  - dans une session Wayland : XWayland.
Outils du système employés s'ils sont là : xdg-open (ouvrir un lien ou un dossier),
wl-copy, xclip ou xsel (copier un texte reçu), gnome-session-inhibit (garder l'écran
allumé sous GNOME), le portail du bureau ou zenity (choisir un fichier).


ENGLISH

Run without installing, from this folder:
    ./bin/vorqalux

Install for the current user (application menu included):
    mkdir -p ~/.local
    cp -r bin share ~/.local/
The menu entry runs "vorqalux": ~/.local/bin must be in the PATH of the session. If it is not,
write the full path in the entry:
    sed -i "s#^Exec=vorqalux#Exec=$HOME/.local/bin/vorqalux#" \
        ~/.local/share/applications/com.vorqalux.app.desktop

Update: close VORQALUX, remove the old version, then install the new one.

Remove (received files, in VORQALUX under the downloads folder, and application data, in
~/.local/share/vorqalux, are kept):
    rm ~/.local/bin/vorqalux
    rm ~/.local/share/applications/com.vorqalux.app.desktop
    rm ~/.local/share/man/man1/vorqalux.1
    rm ~/.local/share/icons/hicolor/*/apps/com.vorqalux.app.png

Needed:
  - the system C library (glibc) @GLIBC@ or later;
  - a Vulkan driver for the graphics card (Mesa, or the vendor's);
  - libgcc_s, libvulkan, libX11, libX11-xcb, libxcb, libXcursor, libXi, libxkbcommon,
    libxkbcommon-x11 and libdbus-1;
  - in a Wayland session: XWayland.
System tools used when present: xdg-open (open a link or a folder), wl-copy, xclip or
xsel (copy a received text), gnome-session-inhibit (keep the screen on under GNOME), the
desktop portal or zenity (choose a file).


Licence / License: LICENSE.txt, NOTICE.txt (Apache 2.0)
Composants tiers / Third-party components: THIRD_PARTY_NOTICES.txt,
COPYRIGHT-library.html
