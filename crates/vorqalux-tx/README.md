# vorqalux-tx

Sends a file by light, from a screen to a camera, with no network between the two devices. This crate
prepares the file and produces the images to show, as 8-bit grey buffers. Drawing them on a screen is up to
your application. The receiving side is `vorqalux-rx`, or the VORQALUX applications.

The signal is FF1, the one the VORQALUX applications use: each image is a dense grid of light and dark cells,
and the sender shows the images in a loop until it is stopped. Nothing comes back from the receiver.

**Status: experimental, 0.x.** Any release may change the API, and the signal format is experimental too.
Error messages and most of the API documentation are in French.

## Use

- `TxSession` prepares a file or a buffer: SHA-256, Merkle tree, manifest.
- `ff1::Ff1StateProducer` decides which data each image carries.
- `ff1::Ff1Renderer` draws the image, one byte per pixel. Show one image pixel on one screen pixel, without
  smoothing, for the hold time (the VORQALUX applications use 50 ms).

This function writes one pass over a file as images in a folder. It comes from `examples/send_states.rs`, in
this package:

```rust,no_run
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

Anyone who can film the screen can receive the file. The images flash: warn the people in front of the
screen before you start.

The `runtime` module is outside the reviewed API and may disappear.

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
