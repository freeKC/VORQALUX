# Rust: vorqalux-tx and vorqalux-rx

At the end of this page you will have sent a file as a folder of images and rebuilt it from that
folder, with the two Rust crates and nothing else. The same code, with your screen and your camera
in place of the folder, is what an application does.

[Overview](index.md) · Rust · [C and C++](c-cpp.md) · [Android](android.md) · [Web](web.md) ·
[Other platforms](other-platforms.md) · [Protocol](protocol.md) · [Reference](reference.md)

## Run the examples

From the root of a clone of the repository:

```sh
cargo run -p vorqalux-tx --example send_states -- report.pdf target/vq-demo/images
cargo run -p vorqalux-rx --example receive_states -- target/vq-demo/images target/vq-demo/reception
```

The first command writes one PGM image per state into `target/vq-demo/images/`, which must be
empty or absent. The second reads them back, accepts the file without asking (an app would ask),
and prints where it published the file and its SHA-256. Compare it with `sha256sum report.pdf`.

Start with a small file. Each 1280 × 720 image takes 921 615 bytes, and a 300 000-byte file gave
99 of them, 88 MB, in a test run: count about 0.3 GB of images per MB of file. Writing under
`target/` keeps them out of git's way.

## Add them to your project

Both crates are published on crates.io, at 0.4.0, since 2026-12-29
([vorqalux-tx](https://crates.io/crates/vorqalux-tx), [vorqalux-rx](https://crates.io/crates/vorqalux-rx)).
Take only the direction you need:

```sh
cargo add vorqalux-tx   # to send
cargo add vorqalux-rx   # to receive
```

Their documentation is on docs.rs: [vorqalux-tx](https://docs.rs/vorqalux-tx),
[vorqalux-rx](https://docs.rs/vorqalux-rx). The twelve `vq-*` crates that come with them are
internal: do not depend on them directly.

They need Rust 1.85 or later with the versions of the repository's `Cargo.lock`. In a new project, cargo
may choose more recent dependencies, which sometimes need a more recent Rust.

Copy the repository's build profile into your `Cargo.toml`. Without it the dependencies are built unoptimized, and
RaptorQ keeps debug checks that make a decode about a thousand times slower: in a project outside
the repository, the in-memory round trip below took 127.7 s in the dev profile and 0.90 s with
these lines added (TEST, one machine):

```toml
[profile.dev.package."*"]
opt-level = 3

[profile.dev.package.raptorq]
debug-assertions = false
overflow-checks = false
```

## Where it runs

| | Emission | Reception |
|---|---|---|
| Windows 11 x64 | Examples and workspace tests pass (TEST, 2026-12-16) | Same |
| Linux | Full check suite passed on an Ubuntu machine, workspace tests and the test of these examples included (TEST, 2026-12-17) | Same |
| macOS | Workspace tests, and the test that runs these examples, passed on an Intel Mac under macOS 10.15 (TEST, 2026-12-24); built for Apple Silicon inside the desktop application, never run there | Same |
| Android | Built inside the app's internal JNI libraries; no public binding | Same |
| iOS | Built for arm64 inside the static library of the C interface, linked by the iPhone application (version 0.3.3 on the App Store); no public Swift binding | Same |
| WebAssembly | With `default-features = false` (no threads, no clock reads), as the web sender does; built for `wasm32-unknown-unknown` by the CI | No: `vorqalux-rx` turns on threads and files |

## Send

The example prepares a file and writes one pass over it, one 8-bit grey image per state.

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

`TxSession::open` reads the whole file before anything else: SHA-256, Merkle tree, manifest. The
callback gets the bytes read and the total; the `AtomicBool`, set from another thread, cancels.
For bytes that are not in a file, `TxSession::from_source` takes a
`vorqalux_tx::content::MemorySource` (the round trip below does that).

`Ff1Format::default_for(1280, 720)` lays out FF1 for a frame of that size in physical pixels. Pick
the size from the area you will draw in; a smaller frame carries less per state.
`Ff1StateProducer` decides which data each state carries and `Ff1Renderer` draws it:
`render_state` returns width × height bytes, one luminance byte per pixel, row after row,
0 for black.

To show the states instead of writing them, keep the loop and replace the file writing by your
drawing code. Leave `max_tours` at its default, `None`, and the producer loops until you stop
calling it. Draw one image pixel on one screen pixel, with no smoothing, for the hold time
(the apps use 50 ms).

## Receive

The example reads the images in name order. In an app they would be the Y planes of the camera
images, in capture order.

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

`Ff1Receiver` finds the FF1 signal in each image and decodes states on the calling thread.
`FrameInput` wants a plane with no row padding, a frame number, the capture time if the camera
gives one, and how many frames the camera says it dropped. `Receiver::open` opens a store in a
folder; `ff1_limits(MAX_RX_WINDOW)` sizes it for any window a sender can choose; `Ff1Ingest`
passes it the decoded states.

`set_time` gives the receiver its only clock, in milliseconds; the example derives it from the
capture time of each image. The `confirm` line is where an app stops and asks.
`pending_manifest` gives the announced name, size and `manifest_id`. There is no `reject`: if the
user says no, stop feeding images and drop the receiver. Calling `confirm` for another file closes
the transfer in progress, so finalize one file before you accept the next. `run_until_idle`
rebuilds and verifies whatever chunks are ready; call it after each image. When `state()` is `RxState::FinalVerify`, every chunk is verified and `finalize` checks the
SHA-256 of the whole file before publishing it.

If your camera delivers padded rows, copy the plane without the padding first, or use
`ff1::realtime::Ff1Realtime`, which takes a row stride, runs on worker threads and never blocks
the caller.

### After receiving: text or link

Once the file is published, `delivered::classify_delivered(name, bytes)` tells whether it is an
ordinary file, a short text (a UTF-8 `.txt` file of at most 64 KiB) or a single `http` or `https`
address. The function does not read the network and opens nothing. Show a text through
`display_text`, which makes control and format characters (invisible, bidirectional) visible
(`is_display_hidden` tells which), and copy the received text as it is. Open a link only on a user gesture, after passing the
address through `parse_link` again, and open only the address it returns. `Link::host`, to show
alone, is in ASCII lower case (`display_host`); `Link::url` keeps the case received. The file is still
delivered as before. The Android application uses it, through its JNI bridge, since version
0.3.4, and shows the host in lower case since version 0.3.5, on Google Play since 23 December 2026
(version 0.3.4 showed it in the case received). The Windows application uses it since version 0.3.2,
and the iPhone application, through the C interface, since version 0.3.3, on the App Store since
24 December 2026. The rule may change. The test
cases, readable from any language, are in
[`vecteurs.json`](../../../crates/rx/tests/contenu_livre/vecteurs.json).

## Full example: both sides in memory

This is also the end-to-end test of the two crates. A file in memory is sent; each state goes to
the receiver as if a perfect camera had filmed it, except one in ten, dropped on purpose. The
receiver's store is in memory too.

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

In the project tests a 300 000-byte file comes back intact, and so does an empty one. That proves
the software path, not the optical one.

```sh
cargo run -p vorqalux-examples --example round_trip
```

## A command-line program on the public API

`examples/rust` builds `vorqalux-sdk-example`, which uses the two crates and nothing else. It
writes the states of a file to a folder and rebuilds the file from such a folder. Subcommands
have French aliases, `envoyer` and `recevoir`.

```sh
cargo run -p vorqalux-examples -- send photo.jpg target/vq-demo/img          # prints the SHA-256
cargo run -p vorqalux-examples -- receive target/vq-demo/img copy.jpg        # asks before accepting
cargo run -p vorqalux-examples -- receive target/vq-demo/img copy.jpg --yes --store target/vq-demo/store
```

`send` refuses a folder that is not empty, since old states would be read back with the new
ones. `receive` refuses an output file that already exists before it decodes anything, and stops
at the first complete file. With `--store`, verified chunks are kept in a folder: a second run
resumes an unfinished transfer, or copies out again a file it already received. Without it the
receiver works in memory and holds the whole file there:

<!-- snippet: examples/rust/src/main.rs#storage -->
```rust
    // A folder store keeps the verified parts on disk: a later run resumes from them.
    let limits = ff1_limits(vorqalux_rx::ff1::MAX_RX_WINDOW);
    let receiver = match options.get("--store") {
        Some(dir) => Receiver::open(Path::new(dir), limits)?,
        None => Receiver::with_storage(Box::new(MemoryStorage::new()), limits)?,
    };
```

The consent prompt. The name is shown quoted, since it comes from the sender:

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

Publishing, then copying out with `File::create_new`, which fails rather than overwrite:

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

## Things to know on desktop

Both crates turn on threads and file access in the crates under them. By default `Ff1Renderer`
draws on the global `rayon` pool, one thread per core. `set_parallel(false)` keeps it on the
calling thread; `set_thread_pool` takes a pool of your own, built with the same major version of
`rayon`, which the crates do not re-export. `Receiver::with_storage(Box::new(MemoryStorage::new()),
limits)` gives a receiver that touches no disk, and keeps the whole file in memory.

Size: the release build of `vorqalux-sdk-example`, which links both crates, is 2 226 176 bytes
(2.1 MiB) on Windows x64 with the repository's release profile (TEST, 2026-12-16).

The receiver keeps time only through `Receiver::set_time`, in milliseconds of your monotonic
clock. The sender asks you for no clock; the display timing is yours.

The display loop, the hold time and the screen refresh belong to your app. The `runtime` module
of `vorqalux-tx` contains the cadence code and the frame-fitting rule of the Windows app
(`runtime::surface::fit_surface`), but it is outside the reviewed exports and may change.

`Ff1CodeSet::Decided` accepts LDPC codes 0 to 3. Codes 4 to 6 need `Ff1CodeSet::WithExperimental`
on both sides. The older P0 profile is exposed too (`vorqalux_tx::p0`, `vorqalux_rx::p0`); the
apps no longer use it.

## What the Rust API does not do yet

You assemble six pieces yourself (session, producer, renderer; decoder, ingest, receiver), where
the project design plans one `Sender` and one `Receiver` with events. Fitting the frame to a
screen, turning a hold time into refreshes and drawing a random first counter are only in the
unstable `runtime` module. A pending manifest cannot be rejected. The `Storage` trait is not
exported, so a store of your own (OPFS, Android's document provider) is not possible; folders and
`MemoryStorage` are. Errors are enums with French messages and no stable codes. `FrameInput` has
no row stride.
