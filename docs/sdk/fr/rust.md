# Rust : vorqalux-tx et vorqalux-rx

Au bout de cette page, vous aurez envoyé un fichier sous forme d'un dossier d'images et l'aurez
reconstruit depuis ce dossier, avec les deux crates Rust et rien d'autre. Mettez votre écran et
votre caméra à la place du dossier : c'est ce que fait une application.

[Vue d'ensemble](index.md) · Rust · [C et C++](c-cpp.md) · [Android](android.md) · [Web](web.md) ·
[Autres plateformes](other-platforms.md) · [Protocole](protocol.md) · [Référence](reference.md)

## Lancer les exemples

Depuis la racine d'un clone du dépôt :

```sh
cargo run -p vorqalux-tx --example send_states -- rapport.pdf target/vq-demo/images
cargo run -p vorqalux-rx --example receive_states -- target/vq-demo/images target/vq-demo/reception
```

La première commande écrit une image PGM par état dans `target/vq-demo/images/`, qui doit être
vide ou absent. La seconde les relit, accepte le fichier sans rien demander (une application
demanderait), et affiche où elle l'a publié ainsi que son SHA-256, à comparer avec
`sha256sum rapport.pdf`.

Commencez par un petit fichier. Chaque image de 1280 × 720 occupe 921 615 octets, et un fichier de
300 000 octets en a donné 99, soit 88 Mo, lors d'un essai : comptez environ 0,3 Go d'images par Mo
de fichier. Les écrire sous `target/` les tient à l'écart de git.

## Les ajouter à votre projet

Les deux crates sont publiées sur crates.io en 0.4.0 depuis le 2026-12-29
([vorqalux-tx](https://crates.io/crates/vorqalux-tx), [vorqalux-rx](https://crates.io/crates/vorqalux-rx)).
Ne prenez que le sens qui vous sert :

```sh
cargo add vorqalux-tx   # pour envoyer
cargo add vorqalux-rx   # pour recevoir
```

Leur documentation est sur docs.rs : [vorqalux-tx](https://docs.rs/vorqalux-tx),
[vorqalux-rx](https://docs.rs/vorqalux-rx). Les douze crates `vq-*` qui viennent avec elles sont
internes : n'en dépendez pas directement.

Il faut Rust 1.85 ou plus récent avec les versions du `Cargo.lock` du dépôt. Dans un projet neuf, cargo
peut choisir des dépendances plus récentes, qui demandent parfois un Rust plus récent.

Recopiez dans votre `Cargo.toml` le profil de construction du dépôt. Sans lui, les dépendances sont compilées sans
optimisation et RaptorQ garde des contrôles de mise au point qui rendent un décodage environ mille
fois plus lent : dans un projet hors du dépôt, l'aller-retour en mémoire plus bas a pris 127,7 s en
profil dev, et 0,90 s avec ces lignes (TEST, une machine) :

```toml
[profile.dev.package."*"]
opt-level = 3

[profile.dev.package.raptorq]
debug-assertions = false
overflow-checks = false
```

## Où ça tourne

| | Émission | Réception |
|---|---|---|
| Windows 11 x64 | Exemples et tests de l'espace de travail passent (TEST, 2026-12-16) | Idem |
| Linux | Suite de contrôle complète passée sur une machine Ubuntu, tests de l'espace de travail et essai de ces exemples compris (TEST, 2026-12-17) | Idem |
| macOS | Tests de l'espace de travail et essai de ces exemples passés sur un Mac Intel sous macOS 10.15 (TEST, 2026-12-24) ; compilé pour Apple Silicon dans l'application de bureau, jamais exécuté sur un tel Mac | Idem |
| Android | Compilé dans les bibliothèques JNI internes de l'application ; aucune liaison publique | Idem |
| iOS | Compilé pour arm64 dans la bibliothèque statique de l'interface C, liée par l'application iPhone (version 0.3.3 sur l'App Store) ; aucune liaison Swift publique | Idem |
| WebAssembly | Avec `default-features = false` (ni fils, ni lecture d'horloge), comme le fait l'émetteur Web ; compilée pour `wasm32-unknown-unknown` par l'intégration | Non : `vorqalux-rx` active fils et fichiers |

## Envoyer

L'exemple prépare un fichier et en écrit un passage complet, une image en gris 8 bits par état.

<!-- snippet: crates/vorqalux-tx/examples/send_states.rs#send -->
```rust
use std::error::Error;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use vorqalux_tx::ff1::{
    FastConfig, Ff1CodeSet, Ff1Format, Ff1Geometry, Ff1Renderer, Ff1StateProducer,
};
use vorqalux_tx::{TxConfig, TxSession};

/// Writes one carousel tour of `file` as PGM images in `out_dir`. Returns the number of states.
pub fn send(file: &Path, out_dir: &Path) -> Result<u64, Box<dyn Error>> {
    let stop = AtomicBool::new(false); // set it to true to cancel the preparation
    let session = TxSession::open(file, &TxConfig::default(), &mut |_, _| {}, &stop)?;
    let mut format = Ff1Format::default_for(1280, 720); // frame size in physical pixels
    format.code = 1; // LDPC code 1 (rate 1/2), the default FF1 code
    let tours = FastConfig {
        max_tours: Some(1), // one pass over the file; a real sender loops until stopped
        ..FastConfig::default()
    };
    let counter = 0x5EED; // a real sender draws the first counter at random
    let mut producer = Ff1StateProducer::new(session, format, Ff1CodeSet::Decided, tours, counter)?;
    let geometry = Arc::new(Ff1Geometry::new_in(format, Ff1CodeSet::Decided)?);
    let mut renderer = Ff1Renderer::new(geometry, producer.flags(), producer.tag())?;
    std::fs::create_dir_all(out_dir)?;
    let mut count = 0;
    while !producer.carousel().finished() {
        let state = producer.next_state()?;
        let luma = renderer.render_state(state.counter, &state.payload_refs())?;
        let mut image = format!("P5\n{} {}\n255\n", format.width, format.height).into_bytes();
        image.extend_from_slice(luma); // one byte per pixel, row after row
        std::fs::write(out_dir.join(format!("state_{count:06}.pgm")), image)?;
        count += 1;
    }
    Ok(count)
}
```

`TxSession::open` lit d'abord tout le fichier : SHA-256, arbre de Merkle, manifeste. La fonction
de rappel reçoit les octets lus et le total ; l'`AtomicBool`, levé depuis un autre fil, annule.
Pour des octets qui ne sont pas dans un fichier, `TxSession::from_source` prend une
`vorqalux_tx::content::MemorySource` (l'aller-retour plus bas s'en sert).

`Ff1Format::default_for(1280, 720)` dispose FF1 dans une trame de cette taille, en pixels
physiques. Prenez la taille de la zone où vous dessinerez ; une trame plus petite porte moins par
état. `Ff1StateProducer` répartit les données entre les états et `Ff1Renderer` les dessine :
`render_state` rend largeur × hauteur octets, un octet de luminance par pixel, ligne après ligne,
0 pour le noir.

Pour afficher les états au lieu de les écrire, gardez la boucle et remplacez l'écriture du fichier
par votre code d'affichage. Laissez `max_tours` à sa valeur par défaut, `None` : le producteur
tourne alors tant que vous l'appelez. Dessinez un pixel d'image sur un pixel d'écran, sans
lissage, pendant la durée de tenue (50 ms dans les applications).

## Recevoir

L'exemple lit les images dans l'ordre de leurs noms. Dans une application, ce seraient les plans Y
des images de la caméra, dans l'ordre de capture.

<!-- snippet: crates/vorqalux-rx/examples/receive_states.rs#receive -->
```rust
use std::error::Error;
use std::path::{Path, PathBuf};

use vorqalux_rx::ff1::{
    ff1_limits, Ff1CodeSet, Ff1Ingest, Ff1Receiver, Ff1ReceiverConfig, FrameInput, MAX_RX_WINDOW,
};
use vorqalux_rx::{FinalFile, Receiver};

/// Decodes the camera images `images` (PGM files, in capture order) and publishes the file
/// under the reception folder `store`.
pub fn receive(images: &[PathBuf], store: &Path) -> Result<FinalFile, Box<dyn Error>> {
    let mut decoder = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let receiver = Receiver::open(store, ff1_limits(MAX_RX_WINDOW))?;
    let mut ingest = Ff1Ingest::new(receiver, Ff1CodeSet::Decided);
    for (i, path) in images.iter().enumerate() {
        let (width, height, luma) = read_pgm(path)?;
        let ts_ns = i as i64 * 33_333_333; // capture time given by the camera, here 30 images/s
        let frame = FrameInput {
            index: i as u64,
            ts: Some(ts_ns),
            dropped_before: 0,
            luma: &luma,
            width,
            height,
        };
        let mut states = decoder.push_frame(&frame).states;
        if i + 1 == images.len() {
            states.extend(decoder.flush()); // last image: no more frames will come
        }
        for state in &states {
            ingest.ingest_state(state);
        }
        let rx = ingest.receiver_mut();
        rx.set_time(ts_ns as u64 / 1_000_000); // the receiver's only clock, in milliseconds
        if let Some(m) = rx.pending_manifest() {
            rx.confirm(m.manifest_id)?; // an app shows m.name and m.file_size, then asks
        }
        rx.run_until_idle()?;
    }
    Ok(ingest.receiver_mut().finalize()?) // checks the SHA-256 of the whole file, publishes it
}
```

`Ff1Receiver` repère le signal FF1 dans chaque image et décode les états sur le fil appelant.
`FrameInput` attend un plan sans bourrage de ligne, un numéro d'image, l'heure de capture si la
caméra la donne, et le nombre d'images que la caméra dit avoir perdues. `Receiver::open` ouvre un
stockage dans un dossier ; `ff1_limits(MAX_RX_WINDOW)` le dimensionne pour toute fenêtre qu'un
émetteur peut choisir ; `Ff1Ingest` lui transmet les états décodés.

`set_time` donne au récepteur sa seule horloge, en millisecondes ; l'exemple la tire de l'heure de
capture de chaque image. La ligne de `confirm` est l'endroit où une application s'arrête pour
demander. `pending_manifest` donne le nom, la taille et le `manifest_id` annoncés. Il n'y a pas de
`reject` : si l'utilisateur refuse, cessez de donner des images et abandonnez le récepteur. Un
`confirm` pour un autre fichier ferme le transfert en cours : finalisez un fichier avant d'accepter
le suivant. `run_until_idle`
reconstruit et vérifie les chunks prêts ; appelez-le après chaque image. Quand `state()` vaut
`RxState::FinalVerify`, tous les chunks sont vérifiés et `finalize` contrôle le SHA-256 du fichier
entier avant de le publier.

Si votre caméra livre des lignes avec bourrage, recopiez d'abord le plan sans lui, ou passez par
`ff1::realtime::Ff1Realtime`, qui accepte un pas de ligne, travaille sur des fils à lui et ne
bloque jamais l'appelant.

### Après la réception : texte ou lien

Une fois le fichier publié, `delivered::classify_delivered(nom, octets)` dit s'il s'agit d'un
fichier ordinaire, d'un petit texte (fichier `.txt` en UTF-8 d'au plus 64 Kio) ou d'une seule
adresse `http` ou `https`. La fonction ne lit pas le réseau et n'ouvre rien. Montrez un texte par
`display_text`, qui rend visibles les caractères de contrôle et de format (invisibles, sens
d'écriture ; `is_display_hidden` dit lesquels), et copiez le texte reçu tel quel. N'ouvrez un lien que sur un geste de
l'utilisateur, après avoir repassé l'adresse par `parse_link`, et n'ouvrez que l'adresse qu'elle
rend. `Link::host`, à montrer seul, est en minuscules ASCII (`display_host`) ; `Link::url` garde la
casse reçue. Le fichier reste livré comme avant. L'application Android s'en sert, par son pont JNI,
depuis la version 0.3.4, et montre l'hôte en minuscules depuis la version 0.3.5, sur Google Play
depuis le 23 décembre 2026 (la 0.3.4 le montrait dans la casse reçue). L'application Windows s'en sert depuis la version 0.3.2,
et l'application iPhone, par l'interface C, depuis la version 0.3.3, sur l'App Store depuis le
24 décembre 2026. La règle peut changer. Les cas d'essai, lisibles depuis tout langage, sont dans
[`vecteurs.json`](../../../crates/rx/tests/contenu_livre/vecteurs.json).

## Exemple complet : les deux côtés en mémoire

C'est aussi le test de bout en bout des deux crates. Un fichier en mémoire est envoyé ; chaque état
passe au récepteur comme s'il avait été filmé par une caméra parfaite, sauf un sur dix, perdu
exprès. Le stockage du récepteur est lui aussi en mémoire.

<!-- snippet: examples/rust/examples/round_trip.rs#round_trip -->
```rust
use std::error::Error;
use std::io::Read;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use vorqalux_rx::ff1::{
    ff1_limits, Ff1Ingest, Ff1Receiver, Ff1ReceiverConfig, FrameInput, MAX_RX_WINDOW,
};
use vorqalux_rx::{MemoryStorage, Receiver, RxState};
use vorqalux_tx::content::MemorySource;
use vorqalux_tx::ff1::{Ff1CodeSet, Ff1Format, Ff1Geometry, Ff1Renderer, Ff1StateProducer};
use vorqalux_tx::{TxConfig, TxSession};

/// Sends `data` under the name `name` and receives it through an ideal camera that loses one
/// frame in ten. Returns the received bytes and the number of states shown.
pub fn round_trip(name: &str, data: &[u8]) -> Result<(Vec<u8>, u32), Box<dyn Error>> {
    // Sender: prepare the source (SHA-256, Merkle tree, manifest), then produce states.
    let source = Box::new(MemorySource::new(data.to_vec()));
    let no_cancel = AtomicBool::new(false);
    let session = TxSession::from_source(
        name,
        source,
        &TxConfig::default(),
        &mut |_, _| {},
        &no_cancel,
    )?;
    let sha256 = session.prepared().file_sha256;
    let mut format = Ff1Format::default_for(1280, 720);
    format.code = 1;
    let mut producer =
        Ff1StateProducer::new(session, format, Ff1CodeSet::Decided, Default::default(), 7)?;
    let geometry = Arc::new(Ff1Geometry::new_in(format, Ff1CodeSet::Decided)?);
    let mut renderer = Ff1Renderer::new(geometry, producer.flags(), producer.tag())?;

    // Receiver: decoder of camera images, then the persistent receiver, here in memory.
    let mut decoder = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let storage = Box::new(MemoryStorage::new());
    let receiver = Receiver::with_storage(storage, ff1_limits(MAX_RX_WINDOW))?;
    let mut ingest = Ff1Ingest::new(receiver, vorqalux_rx::ff1::Ff1CodeSet::Decided);

    for shown in 0..10_000u32 {
        let state = producer.next_state()?;
        let luma = renderer.render_state(state.counter, &state.payload_refs())?;
        if shown % 10 == 9 {
            continue; // this frame never reaches the camera
        }
        let frame = FrameInput {
            index: u64::from(shown),
            ts: Some(i64::from(shown) * 66_666_667),
            dropped_before: 0,
            luma,
            width: usize::from(format.width),
            height: usize::from(format.height),
        };
        for decoded in decoder.push_frame(&frame).states {
            ingest.ingest_state(&decoded);
        }
        let rx = ingest.receiver_mut();
        rx.set_time(u64::from(shown) * 67);
        if let Some(m) = rx.pending_manifest() {
            rx.confirm(m.manifest_id)?; // an app asks the user first
        }
        rx.run_until_idle()?;
        if rx.state() == RxState::FinalVerify {
            let done = rx.finalize()?; // checks the SHA-256 of the whole file, then publishes
            if done.sha256 != sha256 {
                return Err("published file differs from the file sent".into());
            }
            let mut bytes = Vec::new();
            rx.open_final_file()?.read_to_end(&mut bytes)?;
            return Ok((bytes, shown + 1));
        }
    }
    Err("file not complete after 10 000 states".into())
}
```

Dans les tests du projet, un fichier de 300 000 octets revient intact, un fichier vide aussi. Cela
prouve le chemin logiciel, pas le chemin optique.

```sh
cargo run -p vorqalux-examples --example round_trip
```

## Un programme en ligne de commande sur l'API publique

`examples/rust` construit `vorqalux-sdk-example`, qui n'emploie que les deux crates. Il écrit les
états d'un fichier dans un dossier et reconstruit le fichier depuis un tel dossier. Les
sous-commandes ont leur nom français, `envoyer` et `recevoir`.

```sh
cargo run -p vorqalux-examples -- envoyer photo.jpg target/vq-demo/img        # affiche le SHA-256
cargo run -p vorqalux-examples -- recevoir target/vq-demo/img copie.jpg       # demande avant d'accepter
cargo run -p vorqalux-examples -- recevoir target/vq-demo/img copie.jpg --yes --store target/vq-demo/stock
```

`envoyer` refuse un dossier qui n'est pas vide, puisque d'anciens états seraient relus avec les
nouveaux. `recevoir` refuse un fichier de sortie qui existe déjà avant de rien décoder, et
s'arrête au premier fichier complet. Avec `--store`, les chunks vérifiés restent dans un dossier :
un second lancement reprend un transfert inachevé, ou ressort un fichier déjà reçu. Sans, le
récepteur travaille en mémoire et y garde le fichier entier :

<!-- snippet: examples/rust/src/main.rs#storage -->
```rust
    // A folder store keeps the verified parts on disk: a later run resumes from them.
    let limits = ff1_limits(vorqalux_rx::ff1::MAX_RX_WINDOW);
    let receiver = match options.get("--store") {
        Some(dir) => Receiver::open(Path::new(dir), limits)?,
        None => Receiver::with_storage(Box::new(MemoryStorage::new()), limits)?,
    };
```

La demande de consentement. Le nom s'affiche entre guillemets, puisqu'il vient de l'émetteur :

<!-- snippet: examples/rust/src/main.rs#consent -->
```rust
/// Consent: the receiver waits for `confirm` before it starts receiving a new file.
fn consent_and_decode(rx: &mut Receiver, now_ms: u64, ask: bool) -> Result<(), Box<dyn Error>> {
    rx.set_time(now_ms);
    if let Some(m) = rx.pending_manifest() {
        // The name comes from the sender: show it, never use it as a path.
        println!("incoming file: {:?}, {} bytes", m.name, m.file_size);
        if ask {
            print!("accept? [y/N] ");
            std::io::stdout().flush()?;
            let mut answer = String::new();
            std::io::stdin().lock().read_line(&mut answer)?;
            if !answer.trim().eq_ignore_ascii_case("y") {
                return Err("refused".into());
            }
        }
        rx.confirm(m.manifest_id)?;
    }
    rx.run_until_idle()?;
    Ok(())
}
```

La publication, puis la copie par `File::create_new`, qui échoue plutôt que d'écraser :

<!-- snippet: examples/rust/src/main.rs#publish -->
```rust
    match rx.state() {
        // Every chunk verified: hash the whole file, compare with the manifest, publish.
        RxState::FinalVerify => drop(rx.finalize()?),
        // With --store, a transfer finished by an earlier run is taken up again as it is.
        RxState::Complete => println!("already received by an earlier run, copying it"),
        _ => {
            let s = rx.snapshot();
            return Err(match s.manifest {
                Some(m) => format!(
                    "{:?} incomplete: {} of {} bytes verified, show more images",
                    m.name, s.verified_bytes, m.file_size
                ),
                None => format!("no VORQALUX file found in {} images", images.len()),
            }
            .into());
        }
    }
    let info = rx.snapshot().manifest.ok_or("no accepted file")?;
    let mut out = File::create_new(output).map_err(|e| format!("{output}: {e}"))?;
    std::io::copy(&mut rx.open_final_file()?, &mut out)?;
    out.sync_all()?;
```

## Sur un poste de travail

Les deux crates activent les fils et l'accès aux fichiers des crates qu'elles emploient. Par
défaut, `Ff1Renderer` dessine sur le groupe de fils global de `rayon`, un fil par cœur.
`set_parallel(false)` le garde sur le fil appelant ; `set_thread_pool` prend un groupe de fils à
vous, construit avec la même version majeure de `rayon`, que les crates ne réexportent pas.
`Receiver::with_storage(Box::new(MemoryStorage::new()), limites)` donne un récepteur qui ne touche
pas au disque et garde le fichier entier en mémoire.

Taille : la construction release de `vorqalux-sdk-example`, qui lie les deux crates, fait
2 226 176 octets (2,1 Mio) sous Windows x64 avec le profil release du dépôt (TEST, 2026-12-16).

Le récepteur ne connaît l'heure que par `Receiver::set_time`, en millisecondes de votre horloge
monotone. L'émetteur ne vous demande aucune horloge ; la cadence d'affichage est la vôtre.

La boucle d'affichage, la durée de tenue et le rafraîchissement appartiennent à votre application.
Le module `runtime` de `vorqalux-tx` contient le code de cadence et la règle d'ajustement de la
trame de l'application Windows (`runtime::surface::fit_surface`), mais il est hors des réexports
relus et peut changer.

`Ff1CodeSet::Decided` accepte les codes LDPC 0 à 3. Les codes 4 à 6 demandent
`Ff1CodeSet::WithExperimental` des deux côtés. L'ancien profil P0 est exposé lui aussi
(`vorqalux_tx::p0`, `vorqalux_rx::p0`) ; les applications ne s'en servent plus.

## Ce que l'API Rust ne fait pas encore

Vous assemblez six pièces vous-même (session, producteur, rendu ; décodeur, ingestion,
récepteur), là où la conception du projet prévoit un `Sender` et un `Receiver` avec des
événements. L'ajustement de la trame à un écran, la conversion d'une durée de tenue en
rafraîchissements et le tirage d'un premier compteur au hasard ne se trouvent que dans le module
instable `runtime`. Un manifeste en attente ne peut pas être refusé. Le trait `Storage` n'est pas
exporté : pas de stockage à vous (OPFS, fournisseur de documents d'Android), seulement des
dossiers et `MemoryStorage`. Les erreurs sont des énumérations à messages français sans code
stable. `FrameInput` n'a pas de pas de ligne.
