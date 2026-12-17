VORQALUX sender for web pages
=============================

<vorqalux-sender> shows a file on the screen as a sequence of images; the
VORQALUX app on a phone ("Receive") reads them with its camera. The file stays
in the browser: nothing is uploaded.

Files
  vorqalux-sender.js          the component (ES module)
  vorqalux-sender.wasm        the sending engine (WebAssembly)
  vorqalux-sender.html        demonstration page
  vorqalux-sender-notice.txt  licence and third-party notices
  choose-a-file.html          example: the visitor chooses a file
  send-this-file.html         example: send a file of your site
  sample.txt                  the small file sent by send-this-file.html

Start in three steps
  1. Unzip this archive.
  2. Copy vorqalux-sender.js and vorqalux-sender.wasm into the same folder
     of your site.
  3. Paste into a page of that folder:

       <script type="module" src="vorqalux-sender.js"></script>
       <vorqalux-sender lang="auto"></vorqalux-sender>

Server settings
  - Serve .wasm files with the type application/wasm.
  - With a Content-Security-Policy, script-src needs 'wasm-unsafe-eval',
    and the page's own origin must be allowed by connect-src (the .wasm
    file) and worker-src (the component runs itself as a Worker).
  - Serve the page from a web server (HTTPS or HTTP); a page opened as a
    local file (file://) does not work.

To send a file of your site, add its address and name:
       <vorqalux-sender lang="auto" src="sample.txt" name="sample.txt"></vorqalux-sender>

VORQALUX: https://vorqalux.com
Source code: https://github.com/freeKC/VORQALUX
Contact: helpdesk@aprogsys.com
Copyright 2026 APROGSYS (https://www.aprogsys.com), Apache-2.0 licence
(vorqalux-sender-notice.txt).


Émetteur VORQALUX pour les pages Web
====================================

<vorqalux-sender> montre un fichier à l'écran sous forme d'une suite d'images ;
l'application VORQALUX d'un téléphone (« Recevoir ») les lit avec la caméra.
Le fichier reste dans le navigateur : rien n'est envoyé.

Fichiers
  vorqalux-sender.js          le composant (module ES)
  vorqalux-sender.wasm        le moteur d'émission (WebAssembly)
  vorqalux-sender.html        page de démonstration
  vorqalux-sender-notice.txt  licence et avis des composants tiers
  choose-a-file.html          exemple : le visiteur choisit un fichier
  send-this-file.html         exemple : envoyer un fichier de votre site
  sample.txt                  le petit fichier qu'envoie send-this-file.html

Démarrage en trois étapes
  1. Décompressez cette archive.
  2. Copiez vorqalux-sender.js et vorqalux-sender.wasm dans un même dossier
     de votre site.
  3. Collez dans une page de ce dossier :

       <script type="module" src="vorqalux-sender.js"></script>
       <vorqalux-sender lang="auto"></vorqalux-sender>

Réglages du serveur
  - Servez les fichiers .wasm avec le type application/wasm.
  - Avec une politique Content-Security-Policy, script-src doit contenir
    'wasm-unsafe-eval', et l'origine de la page doit être admise par
    connect-src (le fichier .wasm) et worker-src (le composant se lance
    lui-même comme Worker).
  - Servez la page par un serveur Web (HTTPS ou HTTP) ; une page ouverte
    comme fichier local (file://) ne fonctionne pas.

Pour envoyer un fichier de votre site, donnez son adresse et son nom :
       <vorqalux-sender lang="auto" src="sample.txt" name="sample.txt"></vorqalux-sender>

VORQALUX : https://vorqalux.com
Code source : https://github.com/freeKC/VORQALUX
Contact : helpdesk@aprogsys.com
Copyright 2026 APROGSYS (https://www.aprogsys.com), licence Apache-2.0
(vorqalux-sender-notice.txt).
