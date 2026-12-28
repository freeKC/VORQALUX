# vorqalux-rx

Receives a file sent by light, from a screen to a camera, with no network between the two devices. This
crate decodes camera images, given as 8-bit luminance planes, rebuilds the file and checks its SHA-256.
Opening the camera is up to your application. The sending side is `vorqalux-tx`, or the VORQALUX
applications.

The signal is FF1, the one the VORQALUX applications use: each image is a dense grid of light and dark cells,
and the sender shows the images in a loop until it is stopped. The receiver sends nothing back.

**Status: experimental, 0.x.** Any release may change the API, and the signal format is experimental too.
Error messages and most of the API documentation are in French.

## Use

- `ff1::Ff1Receiver` finds the signal in each image and decodes it.
- `ff1::Ff1Ingest` passes the result to a `Receiver`, which keeps its data in a folder (`Receiver::open`) or
  in memory (`MemoryStorage`).
- `Receiver::pending_manifest` gives the announced name and size: ask the user, then call `confirm`.
- `Receiver::finalize` checks the SHA-256 of the whole file before publishing it.

This function receives a file from a list of images. It comes from `examples/receive_states.rs`, in this
package, where `read_pgm` reads the images from files:

```rust,no_run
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

/// Yours to write: width, height and luminance plane of one camera image, without row padding.
fn read_pgm(_image: &Path) -> Result<(usize, usize, Vec<u8>), Box<dyn Error>> {
    unimplemented!()
}
```

The file name comes from the sender: show it, never use it as a path.

This crate does not build for WebAssembly. The `runtime` module is outside the reviewed API and may
disappear.

## Build profile

RaptorQ keeps debug checks that make a decode about a thousand times slower in the dev profile. Add this
to the `Cargo.toml` at the root of your project:

```toml
[profile.dev.package."*"]
opt-level = 3

[profile.dev.package.raptorq]
debug-assertions = false
overflow-checks = false
```

The minimum Rust version is 1.85. On a toolchain that old, keep the dependencies at versions that support
it, for example `cargo update sha2 --precise 0.11.0`.

## Links

- Rust guide, with a full example of both sides: <https://github.com/freeKC/VORQALUX/blob/main/docs/sdk/en/rust.md>
- Source code: <https://github.com/freeKC/VORQALUX>
- Project: <https://vorqalux.com>, contact helpdesk@aprogsys.com

The crates named `vq-*` that this one depends on are internal components, without a stability promise of
their own.

Licence: Apache-2.0. Copyright 2026 APROGSYS.
