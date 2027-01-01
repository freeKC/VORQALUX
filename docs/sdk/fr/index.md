# SDK VORQALUX

Lisez cette page avant d'écrire la moindre ligne. Elle dit laquelle des deux bibliothèques il
vous faut, à quoi ressemble un transfert vu de chaque côté, et ce que votre application doit faire
elle-même parce que les bibliothèques ne le feront pas. Le code est dans les pages suivantes. Les
exemples Rust et C, et le test Kotlin, y sont compilés et exécutés par les tests du projet ; les
extraits Web sont recopiés de la documentation de l'élément et contrôlés à l'identique.

| Page | Ce qu'elle vous permet de faire |
|---|---|
| [rust.md](rust.md) | Envoyer et recevoir un fichier avec les crates Rust `vorqalux-tx` et `vorqalux-rx` |
| [c-cpp.md](c-cpp.md) | Envoyer et recevoir depuis C avec l'interface expérimentale `vorqalux.h` |
| [android.md](android.md) | Envoyer et recevoir depuis une application Android avec le SDK Kotlin expérimental `com.vorqalux.sdk` |
| [web.md](web.md) | Mettre l'élément `<vorqalux-sender>` dans une page |
| [other-platforms.md](other-platforms.md) | Savoir où en sont iOS, macOS, Meta Quest 3, .NET et Python |
| [protocol.md](protocol.md) | Écrire votre propre implémentation et la confronter aux vecteurs publiés |
| [reference.md](reference.md) | Retrouver une erreur, un état ou un événement |

Tout ici est expérimental. Les crates Rust sont sur crates.io en 0.4.0 depuis le 2026-12-29
(`cargo add vorqalux-tx vorqalux-rx`), et chaque version 0.x peut casser leur API. Dans le dépôt, elles
ont porté le numéro 0.3.0 du 2026-12-13 au 2026-12-28, alors que leur contenu changeait : pour désigner
un état de cette période, prenez une étiquette ou un commit.

Applications publiées au 2026-12-28 : Android 0.3.5 (Google Play), iPhone 0.3.3 (App Store),
Windows 0.3.5, Linux 0.3.5 et macOS 0.3.5, qui envoie seulement (releases GitHub `windows-v0.3.5`,
`linux-v0.3.5` et `macos-v0.3.5`). Celles de Windows, Linux et macOS emploient les crates Rust, celle
de l'iPhone l'interface C en ABI 3.2, celle d'Android ses propres ponts JNI
(dans les sources, elle emploie le SDK Kotlin depuis le 2026-12-31). Parmi les piles de cette
documentation, quatre sont publiées séparément : les crates Rust, en 0.4.0 (crates.io, 2026-12-29),
l'émetteur Web, en 0.4.0 (`web-v0.4.0`), l'interface C, en archives 3.4.0 (`capi-v3.4.0`, 2026-12-29), et le SDK
Kotlin, en 0.1.0 (Maven Central, `com.vorqalux:vorqalux-sdk`, 2026-12-31). Le récepteur Web, prototype expérimental, n'est servi que
par la page Essayer de vorqalux.com, depuis le 2026-12-28.

VORQALUX est développé par APROGSYS (https://www.aprogsys.com, helpdesk@aprogsys.com). Le dépôt
est github.com/freeKC/VORQALUX.

## Un protocole ouvert

VORQALUX est conçu pour devenir un standard ouvert. Le code est sous licence Apache-2.0. Le format
est décrit dans le dépôt, en français dans ses documents de conception, et en anglais dans un projet de
[spécification 1.0](../../spec/1.0/README.md). Le dépôt contient un code
de référence pour les deux sens et des vecteurs d'essai produits par des oracles écrits à part de
ce code. Chacun peut écrire une implémentation à partir de ces documents. Un transfert ne passe
par aucun serveur ni aucun compte, et aucune liaison réseau ou radio n'y est nécessaire.

Où l'on en est le 2026-12-28 : ce projet de spécification est un document de travail, pas encore la
version 1.0, les formats optiques
employés sont expérimentaux, aucun organisme de normalisation n'a rien adopté, et il n'existe
encore aucune implémentation indépendante du protocole complet. [protocol.md](protocol.md) montre
ce que l'on peut déjà vérifier.

## Deux bibliothèques, un sens chacune

`vorqalux-tx` envoie. Elle lit un fichier, calcule ses empreintes et vous rend les images à
montrer sur un écran, un tampon de luminance 8 bits par image. Elle ne dessine jamais : c'est
votre fenêtre, votre canvas ou votre code GPU qui affiche.

`vorqalux-rx` reçoit. Vous lui donnez des images de caméra ; elle y trouve le signal, le décode,
garde les morceaux qui passent leurs contrôles et reconstruit le fichier. Elle n'ouvre jamais de
caméra.

Une application qui ne fait qu'envoyer ne lie que `vorqalux-tx`. À chaque passage du script
d'intégration, le projet vérifie que la crate d'émission ne contient aucun code de réception, et
l'inverse.

## Comment se passe un transfert

L'émetteur affiche une suite d'images sur un écran ; chacune est un état. Les récepteurs filment
l'écran. Rien ne revient : l'émetteur ne sait ni qui regarde, ni si quelqu'un regarde. Il envoie le
même flux à tous et reboucle sur le fichier jusqu'à ce que l'utilisateur l'arrête.

Les données voyagent dans un code fontaine. N'importe quel ensemble de morceaux assez grand
reconstruit le fichier : un récepteur peut arriver en retard, détourner la caméra ou perdre des
images, il mettra seulement plus longtemps.

Côté émission, la boucle est courte. On prépare le fichier une fois (la bibliothèque le lit pour
calculer son SHA-256, un arbre de Merkle sur ses chunks de 256 Kio et un manifeste de 256 octets).
On choisit la taille de la trame en pixels physiques, pour qu'elle tienne dans la zone d'écran
disponible. Puis on demande l'état suivant, on le montre pendant sa durée de tenue, et on
recommence. Les applications Windows et Android tiennent chaque état 50 ms, soit 6
rafraîchissements d'un écran à 120 Hz.

Côté réception, on ouvre un stockage, dossier ou mémoire. On passe au décodeur chaque image de la
caméra, son plan Y, puis au récepteur les états décodés. Une fois un manifeste lu, le récepteur
attend le consentement : vous montrez le nom et la taille annoncés, l'utilisateur répond, vous
appelez `confirm`. Les chunks sont alors reconstruits et chacun est vérifié contre la racine de
Merkle. Quand tous le sont, `finalize` calcule l'empreinte du fichier entier, la compare au
manifeste, et ce n'est qu'alors que le fichier est publié.

## Vocabulaire

| Mot | Sens |
|---|---|
| Chunk | 256 Kio (262 144 octets) du fichier, reconstruits et vérifiés isolément |
| Manifeste | 256 octets répétés dans le flux : taille, SHA-256, racine de Merkle, nom. Son empreinte, `manifest_id`, identifie le transfert |
| État | Une image du flux : des blocs de données codées, un compteur, une étiquette de session |
| Profil | Le format optique des états. Les applications emploient FF1 (et sa révision à types mêlés FF1-H) ; P0 est plus ancien. Les codes LDPC 0 à 3 sont acceptés par défaut, 4 à 6 seulement sur demande |
| Durée de tenue | Temps pendant lequel un état reste affiché ; la caméra doit le saisir au moins une fois |
| Consentement | Le récepteur ne prend jamais seul un nouveau fichier ; l'application demande, puis appelle `confirm`. Un `confirm` pour un autre fichier ferme le transfert en cours : finissez l'un avant d'accepter le suivant |
| Reprise | Avec un stockage en dossier, les chunks vérifiés restent sur le disque. Revoir le même manifeste, même après un redémarrage, poursuit le transfert. Le récepteur Rust le fait sans redemander (`ManifestOutcome::Resumed`), sauf si vous appelez `set_resume_needs_confirmation(true)` ; le SDK Kotlin aussi, sauf avec `askBeforeResume` ; le récepteur C propose de nouveau le fichier et attend votre réponse, sauf si vous choisissez `VQRX_CONSENT_MANUAL_AUTO_RESUME` (ABI 3.5) |
| Nom reçu | Il vient de l'émetteur ; il ne sert donc jamais de chemin. Le fichier est publié sous un nom assaini (`safe_name`) |

## Ce que votre application doit faire

Prévenir du scintillement. Le signal fait passer de petites zones de l'écran du sombre au clair
plusieurs fois par seconde, ce qui peut déclencher une crise chez une personne atteinte
d'épilepsie photosensible. Aucun profil VORQALUX n'a été caractérisé comme sûr, et la conformité au
critère WCAG 2.3.1 (trois flashs ou sous le seuil) n'a pas été vérifiée. Un émetteur doit
afficher un avertissement avant le premier état, ne démarrer que sur une action volontaire de
l'utilisateur, garder une commande d'arrêt active pendant toute l'émission, et ne jamais lancer le
signal tout seul, ni dans un aperçu ni dans une vidéo.

S'arrêter aussitôt qu'on le demande. Arrêter, c'est cesser de demander des états et afficher une
image neutre au rafraîchissement suivant. L'application Windows s'arrête sur Échap ; l'application
Android sur un appui sur le signal, sur son bouton d'arrêt, sur Retour ou au passage en
arrière-plan.

Sortir vous-même le fichier reçu. Le récepteur n'écrit que dans son stockage (dans un dossier :
`sessions/<id du manifeste>/final/<nom assaini>`). Le ranger dans les fichiers de l'utilisateur,
sans rien écraser, vous revient.

Le présenter pour ce qu'il est. Le contrôle SHA-256 prouve que le fichier est arrivé intact ; il ne
dit rien de qui l'a envoyé, et toute caméra qui voit l'écran peut lire le flux. Le chiffrement
avec un code partagé par l'émetteur et le récepteur est à la feuille de route, pas dans les
bibliothèques. En entreprise, VORQALUX est un canal optique autorisé, maîtrisé et auditable comme
un autre, jamais un moyen de passer outre les règles d'un système d'information.

## Ce qui est garanti aujourd'hui

Le code actuel s'y tient, et les tests du projet l'exercent. Un fichier n'est publié que si le
SHA-256 du fichier reconstruit égale celui du manifeste, et un chunk n'est gardé que si sa preuve
de Merkle passe. Le nom reçu ne devient jamais un chemin. Les bibliothèques n'ouvrent aucune
connexion réseau, et l'émetteur ne reçoit rien d'aucun récepteur. Images et octets sont lus par des
analyseurs bornés ; le plus gros fichier accepté par défaut fait 100 Gio.

Ce qui ne l'est pas : aucun débit ni taux de réussite en conditions réelles ; les exemples de ces
pages tournent sans écran ni caméra. Les profils sont expérimentaux et peuvent changer. Un
engagement tient, pris par le propriétaire du projet le 2026-12-20 : les récepteurs VORQALUX,
applications et bibliothèques de réception, liront encore FF1-H pendant douze mois après la
sortie du profil public. Aucune date n'est fixée pour cette sortie, et rien n'est promis sur la
durée pendant laquelle les émetteurs produiront du FF1-H ; les autres profils expérimentaux
peuvent cesser d'être lus par une version future. Depuis l'ABI 3.1, la sortie
`*_engine_info_json` de l'interface C indique le profil et sa révision (champ `profile_details` :
FF1, révision H, bandeau `0xF1`). Le flux
n'est pas chiffré. Les erreurs Rust n'ont pas de code numérique stable (celles de C
et de Kotlin en ont). L'organisation du stockage sur disque n'est pas spécifiée ; ne la lisez pas
directement.

Les modules `runtime` et `interne` de chaque crate sont hors de la liste relue des réexports. Ils
portent le moteur interne des applications et des aides des outils de recherche, et peuvent changer
sans préavis. Les exemples n'y touchent pas.

## Statut par pile et par sens

Engendré depuis `docs/sdk/status.json`, le seul fichier de statut des SDK, que le site lit aussi.
Dans
les cases : Disponible veut dire publié et pris en charge ; Expérimental, fonctionne dans le dépôt
mais instable ; En cours, premier jet en écriture ; Visé, rien d'écrit.

<!-- status-table:begin -->
| Pile | Émission (envoyer) | Réception (recevoir) | Page |
|---|---|---|---|
| Rust : vorqalux-tx, vorqalux-rx | Expérimental. Crate vorqalux-tx, sur crates.io en 0.4.0 depuis le 2026-12-29, API 0.x instable. Prépare un fichier et produit les images à afficher, en tampons mémoire. Les exemples tournent dans les tests du projet. | Expérimental. Crate vorqalux-rx, sur crates.io en 0.4.0 depuis le 2026-12-29, API 0.x instable. Décode des images de caméra en luminance 8 bits, reconstruit le fichier et vérifie son SHA-256. Les exemples tournent dans les tests du projet. | [rust.md](rust.md) |
| Android : SDK Kotlin com.vorqalux.sdk | Expérimental. Sur Maven Central en 0.1.0 depuis le 2026-12-31 (com.vorqalux:vorqalux-sdk), première version, API instable, non employé par l'application Android publiée (0.3.5). Le paquet com.vorqalux.sdk appelle les bibliothèques C par JNI et est essayé sur la JVM d'un PC. Son AAR embarque les bibliothèques natives arm64 et x86_64. Le 2026-12-30, puis le 2026-12-31 avec l'AAR publié, une application d'essai a fait avec lui un transfert simulé sur un téléphone (Galaxy S24+), sans caméra ; x86_64 n'a pas été essayé sur un appareil. L'application publiée émet par son pont interne (libvq_ffi_tx.so) ; celle construite depuis les sources émet par ce SDK depuis le 2026-12-31 : le 2027-01-01, un fichier de 1 Mio émis par l'écran d'un téléphone de ce modèle a été reçu dans un navigateur sur un PC avec sa webcam, d'après l'opérateur (aucun journal de cette réception, SHA-256 non relevé, enregistrement du fichier non vérifié). | Expérimental. Même AAR que l'émission, sur Maven Central en 0.1.0 depuis le 2026-12-31, API instable, non employé par l'application Android publiée (0.3.5). Essayé sur la JVM d'un PC et, dans un transfert simulé sans caméra, sur un téléphone, reprise après un processus tué comprise. Depuis le 2026-12-28, il dit aussi si le contenu reçu est un fichier, un texte ou un lien. Depuis le 2026-12-30, un contenu déjà accepté puis interrompu reprend sans nouvelle question quand il est le premier que voit la réception, sauf si l'application la demande (askBeforeResume). L'application publiée reçoit par son pont interne (libvq_ffi.so) ; celle construite depuis les sources reçoit par ce SDK depuis le 2026-12-31 : le 2027-01-01, en une séance sur un seul téléphone (Galaxy S24+), elle a reçu par la caméra des fichiers de 1 à 30 Mio, de SHA-256 identique. Ni texte ni lien n'ont été essayés ainsi. | [android.md](android.md) |
| Web : élément &lt;vorqalux-sender&gt; (WebAssembly) | Expérimental. Un élément HTML et un module WebAssembly qui émettent un fichier de 32 Mio au plus depuis une page web. Trois fichiers envoyés par Chrome sur un portable sont arrivés intacts sur un téléphone Android (MESURE avec la version 0.3.0, un seul jeu d'appareils). Version 0.4.0 publiée le 2026-12-21 (release GitHub web-v0.4.0) ; trois fichiers reçus intacts par le même modèle de téléphone le 2026-12-22 (MESURE, un seul jeu d'appareils) ; sa vitesse webcam n'a pas encore été reçue. | Expérimental. Un prototype de récepteur, en ligne depuis le 2026-12-28 sur la seule page Essayer de vorqalux.com (ni release GitHub, ni paquet npm) : une page qui décode les images de la caméra en WebAssembly. Il reçoit de bout en bout dans un Chrome sans tête avec une fausse caméra (TEST). L'enregistrement du fichier a été corrigé le 2026-12-18 ; aucune réception complète avec une vraie caméra n'a été contrôlée depuis. Le 2027-01-01, l'opérateur en a annoncé une, d'un fichier de 1 Mio émis par l'écran d'un téléphone, dans un navigateur sur un PC avec sa webcam (aucun journal, SHA-256 non relevé, enregistrement du fichier non vérifié) ; un essai du 2026-12-30, avec la webcam 1080p d'un PC filmant l'écran d'un téléphone, a reçu à environ 5 Kio/s (MESURE, une prise : 18 % d'un fichier de 2,1 Mio en une minute et demie, arrêté avant la fin) ; la version du matin recevait à environ 2 Kio/s. Depuis le 2026-12-23 : petits fichiers reçus sans attendre un chunk entier, texte ou lien reçu montré comme tel (TEST, Chrome sans tête avec une fausse caméra ; pas essayé sur un appareil). | [web.md](web.md) |
| C : vorqalux.h (vorqalux_tx, vorqalux_rx) | Expérimental. ABI 3.5 expérimentale (la 3.1 n'a fait qu'ajouter à la 3.0 ; la 3.2 change des valeurs rendues par la réception, aucune signature ; la 3.3, la 3.4 et la 3.5 ne font qu'ajouter, en réception) : bibliothèque vorqalux_tx, 19 fonctions vqtx_, profil et révision dans son JSON d'identité depuis la 3.1. Son exemple C émet des états que relisent les récepteurs Rust et C (TEST : Windows avec MSVC ; Linux avec gcc et g++ 15, 2026-12-17, en 3.0). Compilée pour iOS arm64 et employée par l'application iPhone, en 3.2 depuis sa version 0.3.3 (App Store, 2026-12-24), en 3.0 avant. Publiée en ABI 3.4, en archives pour Windows x64, Linux x86_64 et Mac Intel, depuis le 2026-12-29 (release GitHub capi-v3.4.0), chacune contrôlée sur son système avec une réception simulée. | Expérimental. Bibliothèque vorqalux_rx, 25 fonctions vqrx_ (19 en 3.3). Son exemple C reconstruit le même fichier que le récepteur Rust (TEST : Windows avec MSVC ; Linux avec gcc et g++ 15, 2026-12-17, en 3.0). Depuis la 3.1 : images YUYV, reconnaissance d'un texte ou d'un lien reçu (TEST : Windows avec MSVC, 2026-12-21 ; Linux avec gcc 15.2, 2026-12-22). Depuis la 3.2 : progression sans le bourrage que le récepteur connaît déjà (TEST : Windows avec MSVC et Linux avec gcc 15.2, 2026-12-23). Depuis la 3.4 : plusieurs caméras, état de l'appareil, trace (TEST, images simulées : Windows avec MSVC, Linux, Mac Intel). Depuis la 3.5, publiée seulement dans l'AAR du SDK Kotlin : reprise automatique d'un contenu déjà accepté, sur demande (TEST, images simulées : Windows avec MSVC). Compilée pour iOS arm64 et employée par l'application iPhone, en 3.2 depuis sa version 0.3.3 (App Store, 2026-12-24), en 3.0 avant. Publiée dans les mêmes archives que l'émission. Essais de l'interface C passés sur un Mac Intel sous macOS 10.15 avec clang 12 d'Apple (TEST, 2026-12-24) ; pas essayée sur Apple Silicon. Compilée pour Android (arm64 et x86_64) dans l'AAR du SDK Kotlin depuis le 2026-12-27 ; celle d'arm64 a été chargée sur un téléphone le 2026-12-30 (transfert simulé), puis employée avec la caméra d'un téléphone du même modèle (Galaxy S24+) le 2027-01-01 par l'application Android construite depuis les sources. | [c-cpp.md](c-cpp.md) |
| C++ | Visé. Une petite surcouche C++ en en-têtes seuls au-dessus de l'interface C. Rien d'écrit. | Visé. Comme l'émission. | [c-cpp.md](c-cpp.md) |
| Apple : Swift (iOS, iPadOS, macOS) | Visé. Aucune liaison Swift publique pour l'instant. L'application iPhone appelle l'interface C par une couche Swift qui lui est propre, non livrée comme SDK. Aucune liaison Swift construite pour macOS. | Visé. Comme l'émission. | [other-platforms.md](other-platforms.md) |
| Meta Quest 3 | Visé. À long terme, par le SDK Android. Aucun casque essayé. | Visé. Comme l'émission. L'accès aux caméras du casque n'est pas vérifié. | [other-platforms.md](other-platforms.md) |
| .NET (C#) | Visé. Par P/Invoke au-dessus de l'interface C. Rien d'écrit. | Visé. Comme l'émission. | [other-platforms.md](other-platforms.md) |
| Python | Visé. Au-dessus de l'interface C ou de l'API Rust. Rien d'écrit. | Visé. Comme l'émission. | [other-platforms.md](other-platforms.md) |
<!-- status-table:end -->
