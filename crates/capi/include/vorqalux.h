/*
 * vorqalux.h : interface C de VORQALUX (ABI 3.5, EXPÉRIMENTALE).
 *
 * Transfert de fichiers par la lumière d'un écran vers une caméra, sans canal retour ni réseau.
 * Deux bibliothèques, un intégrateur peut n'embarquer qu'un sens :
 *   - réception : libvorqalux_rx.so (Linux, Android), vorqalux_rx.dll (Windows) ; préfixe vqrx_ ;
 *   - émission  : libvorqalux_tx.so, vorqalux_tx.dll ; préfixe vqtx_.
 * Aucun symbole n'est exporté par les deux : chaque bibliothèque a ses propres fonctions de version
 * et de dernière erreur. Ce fichier ne déclare, en commun, que des types et des macros.
 *
 * Écrit à la main ; src/entete.rs des crates vorqalux-capi-rx et vorqalux-capi-tx (contrôles
 * communs dans crates/capi/testsupport/entete_checks.rs) le confronte au code Rust : mêmes
 * fonctions et types de paramètres, mêmes valeurs des macros, mêmes champs, décalages et tailles
 * vus par un compilateur C et C++, programme qui appelle chaque fonction, symboles exportés.
 * Décisions : docs/adr/0018-abi-c-experimentale.md.
 *
 * Règles communes (docs/product/PUBLIC_API_DESIGN.md § 7.1) :
 *   - poignées uint64_t opaques, >= 1, jamais réutilisées ; 0 n'est jamais une poignée valide ;
 *     une poignée inconnue, détruite, inventée ou de l'AUTRE sens (vqtx_sender passé à une
 *     fonction vqrx_, et inversement) donne VQ_E_INVALID_HANDLE, jamais un accès mémoire ni une
 *     action sur un autre objet ; leur valeur reste sous 2^63 ;
 *   - structures à premier champ struct_size (macros *_INIT), règle évolutive : en ENTRÉE, la
 *     bibliothèque admet toute taille de celle de la version 3.0 à la sienne (champs absents :
 *     zéro, c'est-à-dire leur défaut ; pour une structure ajoutée depuis, la taille de la version
 *     qui l'introduit) ; au-delà de sa taille, les octets d'une version plus
 *     récente doivent être nuls, sinon VQ_E_INVALID_ARGUMENT (un champ qu'elle ignore n'est jamais
 *     ignoré en silence) ; en SORTIE, l'appelant renseigne struct_size (au moins la taille 3.0),
 *     la bibliothèque écrit min(struct_size, sa taille) octets et met ce nombre dans struct_size ;
 *     un champ reserved doit valoir 0 en entrée ; chaque macro *_INIT donne une valeur à TOUS les
 *     champs, dans l'ordre (aucun avertissement de champ manquant en C11 ni en C++11) ;
 *   - chaînes d'entrée : UTF-8, pointeur + longueur, sans zéro terminal exigé ; une chaîne non
 *     UTF-8 donne VQ_E_INVALID_ARGUMENT ;
 *   - chaînes de sortie (JSON, chemins) : tampon de l'appelant buf de cap octets ; *needed reçoit
 *     TOUJOURS la taille nécessaire, zéro terminal compris ; si cap < *needed, rien n'est écrit et
 *     la fonction rend VQ_E_BUFFER_TOO_SMALL (appel en deux temps : cap = 0 et buf = NULL, puis
 *     allocation et nouvel appel ; un instantané peut grandir entre les deux appels : recommencer) ;
 *   - tampons d'entrée (images, octets) empruntés pendant l'appel seulement : la bibliothèque n'en
 *     garde aucun pointeur ;
 *   - aucune panique ne traverse la frontière ; après une erreur interne (VQ_E_INTERNAL, panique
 *     rattrapée ou non) sur une poignée, celle-ci est fermée (VQ_E_CLOSED ensuite) : seules la
 *     destruction et, en émission, vqtx_halt restent permises ;
 *   - message de la dernière erreur par fil et par bibliothèque (vqrx_last_error_message,
 *     vqtx_last_error_message), en français, NON contractuel : tester le code, pas le texte ; un
 *     succès ne l'efface pas (il décrit la dernière ERREUR du fil, à lire juste après elle) ;
 *   - fils : toutes les fonctions sont sûres entre fils, sur une même poignée ou non. BLOQUANTES
 *     (jamais sur un fil d'interface) : vqrx_open, vqrx_pause, vqrx_finalize, vqrx_destroy,
 *     vqrx_declare_source, vqrx_stop_source, vqrx_start_trace, vqrx_stop_trace, vqtx_prepare_file,
 *     vqtx_prepare_bytes, vqtx_start, vqtx_finish_json, vqtx_destroy ;
 *     vqtx_stage attend au plus timeout_ms. Les autres n'attendent ni le traitement des images
 *     ni une écriture durable (elles peuvent attendre un verrou interne de la poignée). Une
 *     destruction sur un autre fil laisse l'appel en cours finir (VQ_E_CLOSED ou son issue
 *     normale) ; la poignée est ensuite invalide ;
 *   - énumérations ouvertes : un hôte doit tolérer une valeur inconnue.
 *
 * EXPÉRIMENTAL : tant que VQ_ABI_EXPERIMENTAL vaut 1, une version mineure peut encore changer
 * une signature (règle 0.x) ; l'hôte appelle vqrx_check_abi / vqtx_check_abi au chargement et ne
 * mélange pas un en-tête et une bibliothèque de versions différentes.
 */
#ifndef VORQALUX_H
#define VORQALUX_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ------------------------------------------------------------------------- version */

/* Un seul espace de numéros pour l'ABI C et le JNI : 1 et 2 = JNI historique, 3 = première ABI
   commune. vqrx_abi_version() et vqtx_abi_version() rendent (majeur << 16) | mineur.
   3.1 (ajouts seulement, aucune signature, structure ni valeur de la 3.0 changée) :
   VQ_PIXEL_YUYV admis par vqrx_submit_frame, profil et révision dans le JSON de
   vqrx_engine_info_json et vqtx_engine_info_json (champ profile_details), fonction
   vqrx_classify_delivered. Un hôte qui n'emploie que la 3.0 demande vqrx_check_abi(3, 0).
   3.2 (aucune signature, structure ni macro changée hors VQ_ABI_MINOR ; ce sont des VALEURS qui
   changent, en réception) : symbols_needed et symbols_useful de vqrx_progress_info ne comptent
   plus le bourrage que le récepteur connaît ; un petit fichier peut finir avant que
   1024 symboles soient reçus ; host de vqrx_classify_delivered est garanti en minuscules ASCII
   (sous le numéro 3.1, les sources ont porté les deux formes). Un hôte qui dépend de ces valeurs
   demande vqrx_check_abi(3, 2) ; une demande de 3.0 ou de 3.1 reste acceptée.
   3.3 (un ajout seulement, hors de cet en-tête : aucune fonction vqrx_ ni vqtx_, aucune structure,
   aucune valeur ni macro changée hors VQ_ABI_MINOR) : vorqalux_rx exporte une fonction JNI de plus
   pour le SDK Kotlin, nativeClassifyDelivered de la classe RxNative (même réponse que
   vqrx_classify_delivered). Un hôte C n'a rien à changer : vqrx_check_abi(3, 2) reste acceptée.
   3.4 (ajouts seulement, en réception : aucune fonction, structure, valeur ni macro de la 3.3
   changée hors VQ_ABI_MINOR) : plusieurs caméras pour une même réception (vqrx_declare_source,
   vqrx_submit_source_frame, vqrx_stop_source, vqrx_source_config, vqrx_observation,
   VQRX_MAX_SOURCES), état de
   l'appareil (vqrx_set_device_state), trace locale (vqrx_start_trace, vqrx_stop_trace). Un hôte qui
   les emploie demande vqrx_check_abi(3, 4).
   3.5 (un ajout seulement, en réception : aucune fonction, structure ni valeur de la 3.4 changée
   hors VQ_ABI_MINOR) : troisième consentement, VQRX_CONSENT_MANUAL_AUTO_RESUME, qui reprend sans
   nouvel accord une session déjà acceptée, si c'est le premier contenu vu par la réception.
   VQRX_CONSENT_MANUAL, le défaut, garde son sens : il redemande. Un hôte qui emploie la nouvelle
   valeur demande vqrx_check_abi(3, 5). */
#define VQ_ABI_MAJOR 3
#define VQ_ABI_MINOR 5
#define VQ_ABI_EXPERIMENTAL 1

/* ------------------------------------------------------------------------- codes de retour */

/* 0 = succès, > 0 = information non fatale, < 0 = erreur. Table unique (ADR 0018), valeurs
   stables : un code n'est jamais renuméroté ; les valeurs réservées ne sont pas encore rendues. */
typedef int32_t vq_status;

#define VQ_OK                        0
#define VQ_NO_EVENT                  1   /* rien à rendre (aucune offre en attente) */
#define VQ_IN_PROGRESS               2   /* réservé : opération pas à pas à poursuivre */
#define VQ_SKIPPED                   3   /* image ignorée sans copie (source en veille) */
#define VQ_E_INVALID_HANDLE        (-1)
#define VQ_E_INVALID_ARGUMENT      (-2)  /* pointeur nul, chaîne non UTF-8, valeur hors bornes */
#define VQ_E_BUFFER_TOO_SMALL      (-3)  /* tampon de sortie (ou image) trop court */
#define VQ_E_BUSY                  (-4)  /* réservé */
#define VQ_E_PAUSED                (-5)  /* réception en pause : image refusée, comptée */
#define VQ_E_CLOSED                (-6)  /* poignée fermée (finalisée, ou après VQ_E_INTERNAL) */
#define VQ_E_BACKLOG_FULL          (-7)  /* réservé */
#define VQ_E_INTERNAL              (-8)  /* erreur interne, panique rattrapée */
#define VQ_E_QUEUE_FULL            (-9)  /* file d'entrée pleine : image perdue, comptée, NON fatale */
#define VQ_E_INVALID_STATE         (-10) /* appel hors de l'ordre prévu */
#define VQ_E_STORE_IN_USE          (-11) /* magasin déjà ouvert par une autre poignée */
#define VQ_E_IO                    (-12)
#define VQ_E_INVALID_CONFIG        (-13)
#define VQ_E_UNKNOWN_SESSION       (-14)
#define VQ_E_FILE_TOO_LARGE        (-15)
#define VQ_E_INSUFFICIENT_STORAGE  (-16)
#define VQ_E_FINAL_HASH_MISMATCH   (-17)
#define VQ_E_OUT_OF_MEMORY         (-18)
#define VQ_E_CORRUPT               (-19)
#define VQ_E_EXPERIMENTAL_DISABLED (-20) /* réservé */
#define VQ_E_ABI_MISMATCH          (-21)
#define VQ_E_NOT_COMPLETE          (-22) /* fichier non publié (réception incomplète) */
#define VQ_E_NO_ACTIVE_SESSION     (-23)
#define VQ_E_TAG_COLLISION         (-24)
#define VQ_E_SUSPENDED             (-25)
#define VQ_E_UNSUPPORTED_FAMILY    (-26) /* réservé (familles de reconstruction, MIG-2 bis) */
#define VQ_E_HALTED                (-27) /* réservé */
#define VQ_E_CANCELLED             (-28) /* préparation annulée, ou émission arrêtée avant son départ */
#define VQ_E_EMISSION              (-29) /* erreur de la session ou du pré-calcul d'émission */

/* Formats de pixels (énumération ouverte ; valeurs de PUBLIC_API_DESIGN.md § 7.2). */
#define VQ_PIXEL_Y8    1   /* un octet de luminance par pixel */
#define VQ_PIXEL_YUYV  6   /* Y0 U Y1 V (YUY2), deux octets par pixel ; réception seulement (3.1) */
#define VQ_PIXEL_RGBA8 7   /* R, V, B, A ; émission seulement : (l, l, l, 255) */

/* ========================================================================= RÉCEPTION (vqrx_) */

typedef uint64_t vqrx_receiver;

uint32_t  vqrx_abi_version(void);
/* VQ_OK si major == VQ_ABI_MAJOR et min_minor <= mineur de la bibliothèque, sinon
   VQ_E_ABI_MISMATCH. */
vq_status vqrx_check_abi(uint32_t major, uint32_t min_minor);
vq_status vqrx_last_error_message(char *buf, size_t cap, size_t *needed);
/* Identité (bibliothèque, version, ABI, profil FF1, runtime), JSON. */
vq_status vqrx_engine_info_json(char *buf, size_t cap, size_t *needed);

/* Consentement (ADR 0018) : rien d'un fichier offert n'est écrit avant l'accord de l'hôte.
     - VQRX_CONSENT_MANUAL redemande aussi pour une session déjà acceptée puis interrompue : offerte
       de nouveau, marquée VQRX_OFFER_RESUMABLE, reprise seulement après l'accord.
     - VQRX_CONSENT_MANUAL_AUTO_RESUME (depuis 3.5) demande de même pour tout contenu nouveau, mais un
       contenu déjà accepté dans CE magasin reprend dès que son manifeste est revu, sans offre, même
       après un redémarrage du processus. Seulement si c'est le premier contenu vu par cette réception
       (de vqrx_open à vqrx_finalize) : dès qu'un contenu, même nouveau, y a été offert ou reçu, tout
       autre est offert, marqué VQRX_OFFER_RESUMABLE s'il est déjà dans le magasin, et attend
       l'accord. Une reprise impossible est offerte aussi, et vqrx_confirm en rend l'erreur
       (VQ_E_CORRUPT si le fichier publié n'est plus là) : vqrx_delete_session permet alors de
       recevoir de nouveau. Ne pas confirmer n'efface rien : à la réception suivante, le contenu
       reprend ; un refus durable demande vqrx_delete_session, une fois la poignée détruite. Même
       contenu : même manifeste (taille, SHA-256, nom compris) ; un fichier modifié ou renommé est un
       contenu nouveau. Un accord n'a pas de durée : il vaut tant que la session est dans le magasin ;
       vqrx_delete_session le retire. Une session dont le fichier est déjà publié revient de même, à
       l'état COMPLETE. Le budget disque, contrôlé à l'accord, ne l'est de nouveau à la reprise que si
       les données de travail ont disparu. La présence d'une session dans le magasin vaut accord : le
       placer dans un dossier où seul l'hôte écrit. */
#define VQRX_CONSENT_MANUAL             0  /* défaut : vqrx_confirm après vqrx_pending_offer */
#define VQRX_CONSENT_EXPECTED_SHA256    1  /* accord donné d'avance pour le seul fichier de ce SHA-256 */
#define VQRX_CONSENT_MANUAL_AUTO_RESUME 2  /* manuel ; ce qui est déjà accepté reprend seul (3.5) */

typedef struct vqrx_config {
  uint32_t struct_size;            /* sizeof(vqrx_config) */
  uint32_t consent;                /* VQRX_CONSENT_* */
  const char *storage_root;        /* dossier du magasin (créé au besoin), UTF-8, obligatoire */
  size_t storage_root_len;
  uint64_t disk_budget;            /* octets, OBLIGATOIRE (> 0) : PAR SESSION, fichier offert +
                                      temporaires au plus (pas un plafond du magasin) */
  uint64_t max_file_size;          /* octets, 0 = défaut du moteur (100 Gio) */
  uint8_t expected_sha256[32];     /* VQRX_CONSENT_EXPECTED_SHA256 seulement */
  const char *advanced_json;       /* NULL ou objet JSON de réglages avancés (fils, files,
                                      empreintes : configuration de la session rapide FF1) ;
                                      clé inconnue refusée ; accept, expect_sha256, tag,
                                      disk_budget_bytes, max_file_size_bytes interdites ici */
  size_t advanced_json_len;
} vqrx_config;

#define VQRX_CONFIG_INIT { sizeof(vqrx_config), VQRX_CONSENT_MANUAL, NULL, 0, 0, 0, {0}, NULL, 0 }

#define VQRX_FRAME_HAS_TIMESTAMP      (1u << 0)
#define VQRX_FRAME_HAS_FRAME_NUMBER   (1u << 1)
#define VQRX_FRAME_HAS_DROPPED_BEFORE (1u << 2)

/* Image caméra, deux formats (pixel_format), aucun champ de pas de pixel (le format le donne) :
     - VQ_PIXEL_Y8 : plan de luminance, un octet par pixel, row_stride >= width octets d'une ligne
       à la suivante, len >= (height - 1) * row_stride + width. NV12 : passer le plan Y tel quel,
       avec son pas de ligne ;
     - VQ_PIXEL_YUYV (depuis 3.1) : luminance et couleur entrelacées, Y0 U Y1 V (YUY2 de Windows
       et de V4L2), deux octets par pixel : width PAIRE, row_stride >= 2 * width,
       len >= (height - 1) * row_stride + 2 * width ; seuls les octets de luminance sont lus,
       extraits pendant la copie, sans plan intermédiaire. Même décodage que le plan Y8 de la
       même image. L'ordre des octets ne se voit pas : une image UYVY (U Y0 V Y1) déclarée
       VQ_PIXEL_YUYV est acceptée mais rien n'est décodé, sans erreur ; seuls comptent les
       octets pairs, qui doivent porter la luminance.
   Tout autre pixel_format, une largeur impaire en YUYV, un pas de ligne trop court : refus
   (VQ_E_INVALID_ARGUMENT) ; un tampon trop court : VQ_E_BUFFER_TOO_SMALL. */
typedef struct vqrx_frame {
  uint32_t struct_size;            /* sizeof(vqrx_frame) */
  uint32_t present;                /* masque VQRX_FRAME_HAS_* */
  uint32_t width;                  /* pixels, 2 à 16384 */
  uint32_t height;                 /* pixels, 2 à 16384 */
  uint32_t pixel_format;           /* VQ_PIXEL_Y8, ou VQ_PIXEL_YUYV (3.1) */
  uint32_t row_stride;             /* octets d'une ligne à la suivante, >= width (Y8),
                                      >= 2 * width (YUYV) */
  const uint8_t *data;             /* image, empruntée pendant l'appel seulement */
  size_t len;                      /* >= (height - 1) * row_stride + width (Y8),
                                      + 2 * width au lieu de + width (YUYV) */
  int64_t timestamp_ns;            /* horodatage du capteur, horloge monotone de l'hôte */
  uint64_t frame_number;           /* numéro d'image de la caméra */
  uint64_t dropped_before;         /* images perdues avant celle-ci, annoncées par la caméra */
} vqrx_frame;

#define VQRX_FRAME_INIT { sizeof(vqrx_frame), 0, 0, 0, VQ_PIXEL_Y8, 0, NULL, 0, 0, 0, 0 }

#define VQRX_OFFER_RESUMABLE (1u << 0)  /* session persistée de ce magasin, interrompue : confirmer =
                                           la reprendre, ou rendre l'erreur qui l'en empêche */

/* Fichier offert par l'émetteur, en attente d'accord. */
typedef struct vqrx_offer {
  uint32_t struct_size;
  uint32_t flags;                  /* VQRX_OFFER_* */
  uint8_t session_id[32];          /* identifiant du manifeste, à passer à vqrx_confirm */
  uint8_t file_sha256[32];         /* SHA-256 annoncé du fichier */
  uint64_t file_size;
  uint32_t chunk_count;
  uint32_t name_len;               /* longueur complète du nom (octets UTF-8) */
  char name[256];                  /* nom assaini (jamais un chemin), tronqué à une frontière de
                                      caractère si name_len > 255, toujours terminé par un zéro */
} vqrx_offer;

#define VQRX_OFFER_INIT { sizeof(vqrx_offer), 0, {0}, {0}, 0, 0, 0, {0} }

/* État affiché (énumération ouverte).
   VQRX_STATE_COMPLETE : fichier REÇU ET VÉRIFIÉ ; tous les morceaux sont prouvés, le SHA-256 du
   fichier entier est égal à celui du manifeste et le fichier est publié. L'état y vient seul, sans
   vqrx_finalize (sauf "auto_finalize": false dans advanced_json : il reste alors à FINAL_VERIFY
   jusqu'à vqrx_finalize). VQRX_STATE_FINAL_VERIFY : tous les morceaux sont prouvés, le SHA-256 du
   fichier entier n'est pas encore comparé. Une pause (PAUSED) ou l'offre d'un autre fichier
   (AWAIT_CONFIRMATION) remplacent COMPLETE dans ce champ ; chunks_verified == chunk_count reste
   vrai. Une session finie dont l'hôte a retiré le fichier publié reste COMPLETE si elle est confirmée
   avec VQRX_CONSENT_MANUAL (ou reprise par son SHA-256) : vqrx_finalize ne rend alors pas PASS. Le
   résultat qui fait foi est celui de vqrx_finalize, qui relit le fichier publié : VQRX_RESULT_PASS. */
#define VQRX_STATE_UNKNOWN            0
#define VQRX_STATE_SEARCHING          1
#define VQRX_STATE_MANIFEST_PENDING   2
#define VQRX_STATE_AWAIT_CONFIRMATION 3
#define VQRX_STATE_RECEIVING          4
#define VQRX_STATE_FINAL_VERIFY       5
#define VQRX_STATE_COMPLETE           6
#define VQRX_STATE_PAUSED             7
#define VQRX_STATE_LOW_STORAGE        8
#define VQRX_STATE_ERROR              9
#define VQRX_STATE_LOST               10

#define VQRX_PROGRESS_HAS_SESSION (1u << 0)
#define VQRX_PROGRESS_PAUSED      (1u << 1)
/* L'hôte a appelé vqrx_finalize et la réception est arrêtée, quelle qu'en soit l'issue, même si rien
   n'a été reçu ; absent avant cet appel, même fichier reçu. Ne dit PAS que le fichier est reçu. */
#define VQRX_PROGRESS_FINISHED    (1u << 2)

typedef struct vqrx_progress_info {
  uint32_t struct_size;
  uint32_t state;                  /* VQRX_STATE_* */
  uint32_t flags;                  /* VQRX_PROGRESS_* */
  uint32_t chunk_count;
  uint32_t chunks_verified;
  uint32_t reserved;
  uint64_t file_size;
  uint64_t verified_bytes;         /* octets prouvés (Merkle) */
  /* Symboles à réunir : K par morceau, moins le bourrage que le récepteur connaît pour le dernier
     (1 pour un texte de 55 octets ou un fichier vide) ; 0 sans session. Ne change pas pendant une
     session. */
  uint64_t symbols_needed;
  /* Symboles utiles détenus, au plus symbols_needed. L'égalité ne veut PAS dire fichier reçu : la
     réception peut continuer jusqu'à VQRX_STATE_COMPLETE. Ne baisse que si des symboles sont
     abandonnés (morceau purgé après trop d'échecs, ou altéré sur le disque). */
  uint64_t symbols_useful;
  uint64_t frames_submitted;
  uint64_t frames_accepted;
  uint64_t frames_processed;
} vqrx_progress_info;

#define VQRX_PROGRESS_INFO_INIT { sizeof(vqrx_progress_info), 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0 }

#define VQRX_RESULT_UNKNOWN          0
#define VQRX_RESULT_PASS             1  /* fichier publié, SHA-256 relu égal au manifeste */
#define VQRX_RESULT_FAIL             2
#define VQRX_RESULT_INCOMPLETE       3
#define VQRX_RESULT_REFUSED          4
#define VQRX_RESULT_SUSPENDED        5
#define VQRX_RESULT_NOTHING_RECEIVED 6

typedef struct vqrx_result {
  uint32_t struct_size;
  uint32_t status;                 /* VQRX_RESULT_* */
  uint64_t file_size;              /* fichier publié, sinon 0 */
  uint8_t sha256[32];              /* SHA-256 relu sur disque (PASS), sinon zéros */
  uint8_t session_id[32];          /* session du fichier publié, sinon zéros */
} vqrx_result;

#define VQRX_RESULT_INIT { sizeof(vqrx_result), 0, 0, {0}, {0} }

/* Ouvre le magasin et démarre la réception FF1 (fils internes). */
vq_status vqrx_open(const vqrx_config *cfg, vqrx_receiver *out);
/* Soumet une image ; n'attend jamais le traitement (copie de la luminance puis retour). Rend VQ_OK,
   VQ_SKIPPED, VQ_E_QUEUE_FULL (perdue, comptée, non fatale), VQ_E_PAUSED, ou une erreur. Sûre
   depuis le fil caméra, concurremment aux autres appels. */
vq_status vqrx_submit_frame(vqrx_receiver h, const vqrx_frame *frame);
/* Fichier offert en attente d'accord : VQ_OK (out rempli) ou VQ_NO_EVENT. */
vq_status vqrx_pending_offer(vqrx_receiver h, vqrx_offer *out);
/* Accord pour la session session_id (32 octets) : la réception du fichier commence. À donner avant
   vqrx_finalize : ensuite, VQ_OK peut encore être rendu, mais plus rien n'est reçu. */
vq_status vqrx_confirm(vqrx_receiver h, const uint8_t *session_id);
vq_status vqrx_progress(vqrx_receiver h, vqrx_progress_info *out);
/* Instantané complet (JSON de la session rapide FF1, champ abi du runtime). */
vq_status vqrx_snapshot_json(vqrx_receiver h, char *buf, size_t cap, size_t *needed);
/* Pause (BLOQUANTE : jamais sur un fil d'interface) et reprise. */
vq_status vqrx_pause(vqrx_receiver h);
vq_status vqrx_resume(vqrx_receiver h);
/* Fin de la réception (BLOQUANTE) : images restantes traitées, fichier publié s'il est complet,
   SHA-256 relu. Une seule finalisation : les appels suivants rendent le même résultat, ou la
   même erreur si la première a échoué (la finalisation n'est pas retentée). */
vq_status vqrx_finalize(vqrx_receiver h, vqrx_result *out);
/* Bilan complet de la finalisation (JSON) ; VQ_E_INVALID_STATE avant vqrx_finalize. */
vq_status vqrx_result_json(vqrx_receiver h, char *buf, size_t cap, size_t *needed);
/* Chemin du fichier publié (UTF-8) ; VQ_E_INVALID_STATE avant vqrx_finalize,
   VQ_E_NOT_COMPLETE si aucun fichier n'a été publié. */
vq_status vqrx_final_path(vqrx_receiver h, char *buf, size_t cap, size_t *needed);
/* Fermeture (BLOQUANTE) : données rendues durables, magasin libéré ; ni publication ni SHA-256.
   Une session interrompue peut reprendre à la prochaine ouverture du même magasin (consentement).
   Processus tué sans cet appel : les morceaux vérifiés sont gardés ; des autres, ce qui a été reçu
   dans la dernière seconde environ peut manquer, et se reçoit de nouveau. vqrx_pause écrit tout. */
vq_status vqrx_destroy(vqrx_receiver h);
/* Sessions persistées d'un magasin (JSON), sans poignée. */
vq_status vqrx_sessions_json(const char *storage_root, size_t storage_root_len,
                             char *buf, size_t cap, size_t *needed);
/* Supprime une session persistée (fichier publié compris) : VQ_OK, VQ_E_UNKNOWN_SESSION si elle
   n'existe pas, VQ_E_STORE_IN_USE si une poignée a ouvert le magasin. */
vq_status vqrx_delete_session(const char *storage_root, size_t storage_root_len,
                              const uint8_t *session_id);

/* ------------------------------------------------- plusieurs caméras (depuis 3.4) */

/* Une réception peut être alimentée par plusieurs caméras qui filment le MÊME écran : un pipeline par
   source, un seul fichier reconstruit de ce que toutes ont lu. Aucune synchronisation n'est demandée ;
   résolutions et cadences peuvent différer. Sources numérotées de 0 à VQRX_MAX_SOURCES - 1 par l'hôte.
   La source 0 existe dès vqrx_open : c'est celle de vqrx_submit_frame. Pause, reprise, finalisation et
   destruction valent pour toutes. Détail par source : sources et fusion de vqrx_snapshot_json. */
#define VQRX_MAX_SOURCES 8

/* Veille. Dès que deux sources sont en marche, une source non exemptée dont les 60 dernières images
   TRAITÉES ne portaient aucun bandeau lisible (elle ne voit pas l'écran) est mise en veille :
   seule une de ses images sur 10 est analysée, la soumission des autres rend VQ_SKIPPED, sans copie.
   Elle en sort dès qu'une image analysée porte un bandeau. Avec une seule source en marche, jamais
   de veille.
     - La source 0 est exempte tant que l'hôte ne la déclare pas avec VQRX_STANDBY_ALLOWED : déclarer ou
       exempter une autre source ne change rien à vqrx_submit_frame.
     - Une autre source n'est exempte que si elle est déclarée avec VQRX_STANDBY_EXEMPT, ou si son
       indice est dans la liste standby_exempt de advanced_json et qu'aucune déclaration ne dit le
       contraire.
     - Si aucune source en marche n'est exempte, la première déclarée d'entre elles l'est : jamais
       toutes en veille.
   Réglages, dans advanced_json de vqrx_open : standby_after_frames (60 ; 0 : jamais de veille),
   standby_every (10) et standby_exempt (liste d'indices, vide). standby_single_source, qui étend la
   veille à une source seule et supprime les exemptions de fait, est réservée aux essais. */
#define VQRX_STANDBY_DEFAULT 0  /* source nouvelle : comme dit ci-dessus ; source connue : inchangé */
#define VQRX_STANDBY_EXEMPT  1  /* jamais en veille (la caméra qui sert à viser, par exemple) */
#define VQRX_STANDBY_ALLOWED 2  /* peut être mise en veille */

/* Réglages d'une source ; tout à zéro : défauts. Un pipeline compte front_threads + 1 + ldpc_threads
   fils ; ceux de toutes les sources en marche ne dépassent pas max_pipeline_threads (advanced_json de
   vqrx_open ; 16 par défaut, soit trois sources aux réglages par défaut, de 5 fils chacune). */
typedef struct vqrx_source_config {
  uint32_t struct_size;            /* sizeof(vqrx_source_config) */
  uint32_t front_threads;          /* analyse des images : 1 à 8 ; 0 : celui de vqrx_open pour une source
                                      nouvelle, inchangé pour une source connue */
  uint32_t ldpc_threads;           /* code correcteur : 1 à 8 ; 0 : de même */
  uint32_t standby;                /* VQRX_STANDBY_* */
} vqrx_source_config;

#define VQRX_SOURCE_CONFIG_INIT { sizeof(vqrx_source_config), 0, 0, VQRX_STANDBY_DEFAULT }

#define VQRX_OBSERVATION_HAS_GENERATION (1u << 0)
#define VQRX_OBSERVATION_HAS_EXPOSURE   (1u << 1)
#define VQRX_OBSERVATION_HAS_ISO        (1u << 2)

/* Ce que l'hôte sait de la prise d'une image. Un champ n'est lu que si son bit de present est mis ;
   sans lui, la valeur est inconnue. Un bit inconnu est refusé (vqrx_frame, elle, ignore les siens
   depuis la 3.0). */
typedef struct vqrx_observation {
  uint32_t struct_size;            /* sizeof(vqrx_observation) */
  uint32_t present;                /* masque VQRX_OBSERVATION_HAS_* */
  uint64_t generation;             /* numéro de la session de capture, choisi par l'hôte, qui le change à
                                      chaque réouverture de la caméra : le premier frame_number d'une
                                      nouvelle génération n'est comparé à aucun autre, donc aucune
                                      perte n'est déduite d'un saut de numéro entre les deux, même si
                                      les images d'avant n'avaient pas de génération ; une perte
                                      annoncée par dropped_before reste comptée. Une image sans
                                      génération garde la dernière connue de sa source */
  int64_t exposure_ns;             /* durée de pose, en nanosecondes, >= 0 ; recopiée dans l'instantané
                                      et la trace, sans effet sur la réception */
  uint32_t iso;                    /* sensibilité, en ISO (100, 400...) ; recopiée de même */
  uint32_t reserved;               /* 0 (exigé) */
} vqrx_observation;

#define VQRX_OBSERVATION_INIT { sizeof(vqrx_observation), 0, 0, 0, 0, 0 }

/* Déclare la source et, si elle est nouvelle ou arrêtée, démarre son pipeline (BLOQUANTE : création de
   fils ; pendant une pause, il démarre à la reprise). cfg : NULL pour les défauts. Source déjà en
   marche : seul standby peut changer ; un autre nombre de fils est refusé (VQ_E_INVALID_STATE :
   l'arrêter d'abord). VQ_E_INVALID_ARGUMENT : source >= VQRX_MAX_SOURCES, champ hors bornes ou trop de
   fils. VQ_E_IO : le système refuse de créer un fil. Dans les deux cas, rien ne change : une source
   nouvelle n'existe pas, une source arrêtée le reste avec ses réglages. VQ_E_INVALID_STATE après
   vqrx_finalize. */
vq_status vqrx_declare_source(vqrx_receiver h, uint32_t source, const vqrx_source_config *cfg);
/* Soumet une image de la source : même contrat, mêmes formats et mêmes codes que vqrx_submit_frame.
   observation : NULL si rien n'est connu. Source jamais déclarée, arrêtée ou >= VQRX_MAX_SOURCES :
   l'image est refusée et comptée, VQ_E_INVALID_STATE (vqrx_declare_source et vqrx_stop_source rendent
   VQ_E_INVALID_ARGUMENT pour un indice hors bornes). Avec la source 0 et NULL : exactement
   vqrx_submit_frame. */
vq_status vqrx_submit_source_frame(vqrx_receiver h, uint32_t source, const vqrx_frame *frame,
                                   const vqrx_observation *observation);
/* Arrête la source (caméra perdue ou retirée ; BLOQUANTE) : ses images déjà acceptées sont traitées,
   rien d'acquis n'est perdu, les autres sources continuent. Sans effet si elle l'est déjà ;
   vqrx_declare_source la redémarre. La source 0 s'arrête comme les autres. VQ_E_INVALID_ARGUMENT :
   source jamais déclarée ; VQ_E_INVALID_STATE après vqrx_finalize. */
vq_status vqrx_stop_source(vqrx_receiver h, uint32_t source);

/* ------------------------------------------------- diagnostic (depuis 3.4) */

/* État de l'appareil relevé par l'hôte (la bibliothèque ne lit aucun capteur), recopié dans
   l'instantané et la trace (champ device), SANS effet sur la réception. Un objet JSON ; tous les
   champs sont facultatifs, un champ absent ou null est inconnu, un champ d'un autre nom est refusé :
     thermal_status          entier, 0 (aucune gêne) à 6 (arrêt), échelle THERMAL_STATUS_* d'Android ;
                             négatif : inconnu ; plus de 6 : refusé
     thermal_headroom        nombre, sans unité ; 1,0 : seuil du bridage sévère (Android)
     battery_current_ua      entier, microampères, signe propre à l'appareil
     battery_voltage_mv      entier, millivolts
     battery_temperature_dc  entier, dixièmes de degré Celsius
     battery_level_pct       entier, pour cent
     charging                booléen : la batterie se charge réellement
     plugged                 entier : 0 rien de branché, 1 secteur, 2 USB, 4 sans fil, 8 station
   Chaque appel remplace l'état entier ; NULL et 0 : plus rien de connu. JSON refusé :
   VQ_E_INVALID_ARGUMENT, l'état d'avant est gardé. */
vq_status vqrx_set_device_state(vqrx_receiver h, const char *device_json, size_t device_json_len);

/* Borne d'une trace quand l'hôte n'en donne pas : 128 Mio. */
#define VQRX_TRACE_DEFAULT_MAX_BYTES 134217728

/* Issues de vqrx_stop_trace. */
#define VQRX_TRACE_NONE          0  /* aucune fin à dire : pas de trace, ou fin déjà dite ou oubliée */
#define VQRX_TRACE_CLOSED        1  /* fermée par cet appel, complète */
#define VQRX_TRACE_LIMIT_REACHED 2  /* arrêtée d'elle-même à sa borne ; ses lignes sont entières */

/* Trace locale de diagnostic (BLOQUANTE : écriture d'un fichier). Rien n'est écrit sans cet appel.
   Un objet JSON par ligne : l'instantané au départ, puis chaque seconde, aux pauses, aux reprises, à la
   finalisation et à l'arrêt. Une ligne fait de 11 à 23 Kio pour une ou deux sources, de 40 à 46 Kio pour
   huit, soit de 40 à 160 Mio par heure. Contenu NON contractuel.
     - Où : path est CRÉÉ OU REMPLACÉ, quel que soit le fichier, dans un dossier existant ; un lien
       symbolique est suivi et sa cible remplacée. Ne pas y passer un chemin venu d'ailleurs. Un
       fichier par récepteur : deux traces dans le même fichier l'abîment.
     - Combien : le fichier ne dépasse jamais max_bytes (0 : VQRX_TRACE_DEFAULT_MAX_BYTES). La trace
       s'arrête d'elle-même avant la ligne de trop. Hors de disk_budget.
     - Quoi : aucun octet du fichier reçu, mais son nom, sa taille, son SHA-256 et le chemin où il est
       publié : à traiter comme une donnée de l'utilisateur. Le SHA-256 d'un très petit contenu (un
       code, un mot de passe) suffit à le retrouver par essais.
   VQ_E_INVALID_ARGUMENT (chemin vide ou non UTF-8) : rien ne change, une trace en cours continue.
   Sinon une trace en cours est d'abord fermée, même si l'appel échoue ensuite, et la fin de la trace
   d'avant est oubliée : appeler d'abord vqrx_stop_trace pour la connaître. VQ_E_IO : fichier non créé,
   ou première ligne non écrite ; plus aucune trace n'est en cours. Les écritures attendent le
   stockage : s'il est lent, le traitement des images et les autres fonctions, vqrx_progress comprise,
   attendent aussi (jamais la soumission d'une image). Une erreur d'écriture ensuite ferme la
   trace, jamais la réception, et sa dernière ligne peut être coupée : vqrx_stop_trace le dit, et
   trace.active de vqrx_snapshot_json passe à false. */
vq_status vqrx_start_trace(vqrx_receiver h, const char *path, size_t path_len, uint64_t max_bytes);
/* Écrit la dernière ligne et ferme la trace (BLOQUANTE). VQ_OK : *outcome (s'il n'est pas NULL) reçoit
   VQRX_TRACE_*. VQ_E_IO : une écriture a échoué, à cet appel ou avant lui ; la trace est fermée et
   *outcome n'est pas écrit. Une fin n'est dite qu'une fois : l'appel suivant rend VQRX_TRACE_NONE.
   vqrx_destroy ferme aussi la trace, sans rien en dire. */
vq_status vqrx_stop_trace(vqrx_receiver h, uint32_t *outcome);

/* ------------------------------------------------------------- contenu livré (depuis 3.1) */

/* Octets du début d'un fichier qui suffisent à vqrx_classify_delivered : la borne d'un texte
   reconnu (64 Kio) plus un. */
#define VQRX_DELIVERED_HEAD_BYTES 65537

/* Sens d'un fichier livré et VÉRIFIÉ (docs/adr/0019-textes-et-liens-partages.md) : fichier
   ordinaire, petit texte ou lien unique. Sans poignée. À appeler après une finalisation
   VQRX_RESULT_PASS, sur le nom assaini du fichier publié (champ final_file.safe_name de
   vqrx_result_json ; UTF-8, pointeur + longueur) et sur ses octets : le fichier entier, ou ses
   VQRX_DELIVERED_HEAD_BYTES premiers octets au moins (au-delà de 64 Kio, la réponse est "file").
   Rend VQ_OK et, dans buf (appel en deux temps), un JSON d'une ligne, schéma
   "vorqalux-delivered-1" :
     {"schema":"vorqalux-delivered-1","kind":"file"}
     {"schema":…,"kind":"text","text":…,"display":…}
       text : texte reçu (marque d'ordre des octets retirée), à copier ou partager tel quel ;
       display : rendu à MONTRER, caractères de contrôle, invisibles et de sens d'écriture
       remplacés par U+FFFD ;
     {"schema":…,"kind":"link","url":…,"host":…}
       url : seule adresse à montrer puis à ouvrir, casse reçue gardée ; host : à montrer seul
       sur sa ligne, en minuscules ASCII.
   Un lecteur tolère des champs en plus ; un kind inconnu vaut "file".
   Règle (ADR 0019, informative, seuils révisables) : nom terminé par .txt (casse indifférente),
   au plus 64 Kio, UTF-8 valide ; "link" si le texte, blancs ASCII de tête et de fin retirés,
   n'est qu'une adresse http ou https admise ; sinon "text" ; sinon "file".
   Ce qu'elle garantit : elle CLASSE, rien de plus. Elle n'ouvre rien, ne lance rien, ne lit aucun
   fichier, ne touche pas au réseau et ne résout aucun nom ; le fichier publié n'est pas modifié.
   Un "link" est une adresse conforme à la grammaire de la règle, PAS un avis sur la sûreté du
   site. N'ouvrir un lien que sur un geste de l'utilisateur et, dans ce geste, rappeler cette
   fonction sur l'adresse (nom en .txt, octets de l'adresse) et n'ouvrir que l'url rendue.
   Erreurs : VQ_E_INVALID_ARGUMENT (name non UTF-8, pointeur nul avec une longueur non nulle),
   VQ_E_BUFFER_TOO_SMALL (cap < *needed : rien n'est écrit). */
vq_status vqrx_classify_delivered(const char *name, size_t name_len,
                                  const uint8_t *data, size_t len,
                                  char *buf, size_t cap, size_t *needed);

/* ========================================================================= ÉMISSION (vqtx_) */

/* Modèle « tiré » par l'hôte (ADR 0018, décision 7) : l'hôte prépare un fichier, démarre
   l'émission dans la zone dont il dispose, puis, à chaque rafraîchissement de son écran :
     1. vqtx_stage écrit l'état suivant dans un tampon de l'hôte (fil de travail, peut attendre) ;
        l'état est RÉSERVÉ ; vqtx_commit le rend montrable quand l'hôte l'a copié dans son image ;
     2. vqtx_on_vsync, avec l'instant de la synchronisation verticale, dit s'il faut afficher
        l'image en attente (VQTX_VSYNC_SHOW), garder l'image affichée, ou s'arrêter.
   vqtx_halt arrête TOUT DE SUITE, depuis n'importe quel fil : plus aucun état n'est écrit ni
   montré. L'émetteur est aveugle : aucune information ne revient du récepteur. */

typedef uint64_t vqtx_sender;

uint32_t  vqtx_abi_version(void);
vq_status vqtx_check_abi(uint32_t major, uint32_t min_minor);
vq_status vqtx_last_error_message(char *buf, size_t cap, size_t *needed);
vq_status vqtx_engine_info_json(char *buf, size_t cap, size_t *needed);
/* Ancre l'horloge de la bibliothèque sur l'horloge MONOTONE de l'hôte (celle des instants passés à
   vqtx_on_vsync) : host_now_ns est l'instant présent dans cette horloge. Une fois par processus,
   avant la première émission ; ensuite VQ_NO_EVENT (première ancre gardée). Sans ancre, l'horloge
   des journaux part de 0 au premier emploi, et une ancre posée après ce premier emploi rend
   VQ_NO_EVENT sans effet : le bilan (vqtx_finish_json, champ clock_anchor) dit quelle base vaut. */
vq_status vqtx_set_clock_anchor(uint64_t host_now_ns);

/* Fichier préparé (empreintes calculées, manifeste prêt). */
typedef struct vqtx_prepared {
  uint32_t struct_size;
  uint32_t chunk_count;
  uint64_t file_size;
  uint64_t prepare_ms;
  uint8_t file_sha256[32];
  uint8_t session_id[32];          /* identifiant du manifeste, celui que le récepteur verra */
} vqtx_prepared;

#define VQTX_PREPARED_INIT { sizeof(vqtx_prepared), 0, 0, 0, {0}, {0} }

/* Zone d'émission dont dispose l'hôte (pixels PHYSIQUES, habillage et marges déjà déduits). */
typedef struct vqtx_surface {
  uint32_t struct_size;            /* sizeof(vqtx_surface) */
  uint32_t width;                  /* 1 à 8192 */
  uint32_t height;                 /* 1 à 8192 */
  uint32_t reserved;               /* 0 (exigé) */
  double refresh_hz;               /* cadence MESURÉE des rafraîchissements (> 1, <= 1000) */
  double mode_hz;                  /* fréquence du mode d'affichage relu, 0 = inconnue */
  const char *label;               /* libellé de l'écran (journal, bilan), facultatif, UTF-8 */
  size_t label_len;
} vqtx_surface;

#define VQTX_SURFACE_INIT { sizeof(vqtx_surface), 0, 0, 0, 0.0, 0.0, NULL, 0 }

/* Trame décidée pour la zone : l'hôte dessine frame_width × frame_height au coin
   (origin_x, origin_y) de la zone, le reste sombre ; 1 pixel de trame = 1 pixel de l'écran. */
typedef struct vqtx_start_info {
  uint32_t struct_size;
  uint32_t frame_width;
  uint32_t frame_height;
  uint32_t origin_x;
  uint32_t origin_y;
  uint32_t hold;                   /* rafraîchissements par état */
  uint32_t module;                 /* module émis (pixels) */
  uint32_t reserved;
  double refresh_hz;
  double state_ms_effective;
} vqtx_start_info;

#define VQTX_START_INFO_INIT { sizeof(vqtx_start_info), 0, 0, 0, 0, 0, 0, 0, 0.0, 0.0 }

/* Issues de vqtx_stage. */
#define VQTX_STAGE_NOT_READY 0   /* aucun état prêt (rien n'est écrit) ; seul STAGED écrit le tampon */
#define VQTX_STAGE_STAGED    1   /* un état est écrit dans le tampon, réservé jusqu'à vqtx_commit */
#define VQTX_STAGE_ENDED     2   /* production finie */
#define VQTX_STAGE_STOPPED   3   /* émission arrêtée : rien n'est écrit */
#define VQTX_STAGE_BUSY      4   /* un état attend déjà d'être montré */

/* Décisions de vqtx_on_vsync. */
#define VQTX_VSYNC_KEEP        0 /* garder l'image affichée */
#define VQTX_VSYNC_SHOW        1 /* afficher l'image en attente à ce rafraîchissement */
#define VQTX_VSYNC_FINISHED    2 /* production finie, dernier état tenu : arrêter */
#define VQTX_VSYNC_STOPPED     3 /* émission arrêtée : n'afficher plus aucun état */
#define VQTX_VSYNC_UNDERFLOW   4 /* garder l'image affichée, état prolongé faute d'état prêt */
#define VQTX_VSYNC_NOT_STARTED 5 /* rien n'a encore été écrit */

vq_status vqtx_create(vqtx_sender *out);
/* Préparation d'un fichier (BLOQUANTE : lecture et empreintes ; progression et annulation depuis
   un autre fil). Le fichier ne doit plus changer pendant l'émission. */
vq_status vqtx_prepare_file(vqtx_sender h, const char *path, size_t path_len, vqtx_prepared *out);
/* Préparation d'octets en mémoire (copiés), annoncés sous le nom name. */
vq_status vqtx_prepare_bytes(vqtx_sender h, const char *name, size_t name_len,
                             const uint8_t *data, size_t len, vqtx_prepared *out);
vq_status vqtx_prepare_progress(vqtx_sender h, uint64_t *done, uint64_t *total);
vq_status vqtx_cancel(vqtx_sender h);
/* Trame qui serait émise dans une zone, sans poignée ni émission (JSON : ok, error, fit). Un refus
   (réglages, zone trop petite) est une réponse ok = false, pas une erreur. settings_json : NULL ou
   vide = réglages par défaut. */
vq_status vqtx_preview_json(const char *settings_json, size_t settings_len,
                            const vqtx_surface *surface, char *buf, size_t cap, size_t *needed);
/* Démarre l'émission (trame, géométries, fil de pré-calcul) ; txlog_path : journal d'émission
   local facultatif (NULL, 0 : aucun). Des réglages ou une zone refusés laissent le fichier préparé. */
vq_status vqtx_start(vqtx_sender h, const char *settings_json, size_t settings_len,
                     const vqtx_surface *surface, const char *txlog_path, size_t txlog_path_len,
                     vqtx_start_info *out);
/* Réponse complète du démarrage (JSON : trame, programme, débits calculés, avertissements). */
vq_status vqtx_start_json(vqtx_sender h, char *buf, size_t cap, size_t *needed);
/* Écrit l'état suivant dans pixels (VQ_PIXEL_Y8 : frame_width × frame_height octets ;
   VQ_PIXEL_RGBA8 : quatre fois plus), sans le rendre montrable ; timeout_ms > 0 : attente bornée
   d'un état (amorçage), 0 : sans attente. *outcome reçoit VQTX_STAGE_* ; pixels n'est écrit que
   si *outcome vaut VQTX_STAGE_STAGED (toute autre issue le laisse intact ; il n'a pas besoin
   d'être initialisé). Le tampon est emprunté pendant l'appel ; l'hôte n'y touche pas pendant
   l'appel. Deux appels sur une même poignée sont sérialisés (le second attend le premier). */
vq_status vqtx_stage(vqtx_sender h, uint8_t *pixels, size_t len, uint32_t pixel_format,
                     uint32_t timeout_ms, uint32_t *outcome);
/* L'hôte a copié l'image écrite par vqtx_stage : elle devient montrable. *committed = 1, ou 0 si
   rien n'était réservé ou si l'émission est arrêtée. */
vq_status vqtx_commit(vqtx_sender h, uint32_t *committed);
/* Un rafraîchissement, synchronisation verticale à t_ns (horloge monotone de l'hôte) ; *action
   reçoit VQTX_VSYNC_*. N'attend jamais ni le pré-calcul ni une copie ; peut attendre la fin
   d'une préparation ou d'un vqtx_start en cours sur un autre fil (l'hôte ne l'appelle pas à ce
   moment-là). */
vq_status vqtx_on_vsync(vqtx_sender h, uint64_t t_ns, uint32_t *action);
/* Arrêt IMMÉDIAT et définitif, depuis n'importe quel fil, à tout moment (même pendant un
   vqtx_stage en attente sur un autre fil, qui rend alors VQTX_STAGE_STOPPED). */
vq_status vqtx_halt(vqtx_sender h);
/* Arrête (si ce n'est fait), attend la fin du pré-calcul, ferme le journal et rend le bilan JSON
   (BLOQUANTE ; les appels suivants rendent le même bilan). VQ_E_INVALID_STATE avant vqtx_start. */
vq_status vqtx_finish_json(vqtx_sender h, const char *stopped_by, size_t stopped_by_len,
                           char *buf, size_t cap, size_t *needed);
/* Fermeture (BLOQUANTE) : arrêt, fin du pré-calcul, journal fermé. */
vq_status vqtx_destroy(vqtx_sender h);

#ifdef __cplusplus
}
#endif

#endif /* VORQALUX_H */
