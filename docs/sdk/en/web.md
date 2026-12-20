# Web

With the `<vorqalux-sender>` element, a web page sends a file chosen by the visitor to a phone
running VORQALUX: four static files to serve, two tags in the page, nothing on the server side.
The element is in the main line of the repository since 2026-12-16 (`web/sender/`, module built
from `crates/web-tx`). Reception in a browser is only a prototype, not published.

[Overview](index.md) · [Rust](rust.md) · [C and C++](c-cpp.md) · [Android](android.md) · Web ·
[Other platforms](other-platforms.md) · [Protocol](protocol.md) · [Reference](reference.md)

## Status

Emission is experimental, like the format it sends. On 2026-12-16 the element was tried against a
real phone: Chrome 159 on a laptop (3200 × 2000 panel at 120 Hz), Galaxy S24+ with the VORQALUX
app 0.3.1, held by hand. Files of 600 KiB and 8 MiB came through with the right SHA-256 from a
window; after the review fixes, a 1 MiB file came through in full screen in under 5 seconds, and
taps right after a stop did not restart the signal. One set of devices, single runs. The report is
`research/reports/WEB_premiers_essais.md`; `web/sender/README.md` is the reference for the element.

Reception in a browser is not published: a prototype is in the repository (see below). Package
names `@vorqalux/tx` and `@vorqalux/rx` are planned and not published.

## Build it

The build needs the Rust target `wasm32-unknown-unknown` and Python 3, and it compiles offline,
so fetch the dependencies once first:

```sh
rustup target add wasm32-unknown-unknown
cargo fetch
bash tools/build-web.sh
```

The script prints the folder it fills; by default it is `<cargo target directory>-web-tx/demo`,
so `target-web-tx/demo` in a fresh clone, and `--sortie FOLDER` chooses another. It writes four
files to serve as they are, from the same origin as your page:
`vorqalux-sender.js` (about 51 KiB), `vorqalux-sender.wasm` (about 870 KiB), the demo page
`vorqalux-sender.html` and the licence notice `vorqalux-sender-notice.txt`. `bash tools/ci.sh --wasm-seul` runs the element's checks (`web_*` steps) without
the rest of the CI.

## Put it on a page

These extracts are copied from `web/sender/README.md` § 8 and checked word for word against it;
the project tests do not run them. They contain no inline script or style, so
they work under a strict Content-Security-Policy: the height goes into your style sheet, the
listeners into a module of your own.

<!-- snippet: web/sender/README.md from="<!-- Serve the four files" to="/js/try.js" -->
```html
<!-- Serve the four files of the distribution folder as-is under /demo/ (same origin). -->
<vorqalux-sender lang="en"></vorqalux-sender>
<script type="module" src="/demo/vorqalux-sender.js"></script>
<script type="module" src="/js/try.js"></script>
```

<!-- snippet: web/sender/README.md from="/* site stylesheet */" to="height: 70vh" -->
```css
/* site stylesheet */
vorqalux-sender { height: 70vh; }
```

<!-- snippet: web/sender/README.md from="// /js/try.js" to="await sender.prepare(" -->
```js
// /js/try.js
const sender = document.querySelector("vorqalux-sender");
sender.addEventListener("vorqalux-state", (e) => console.log("state:", e.detail.state));
sender.addEventListener("vorqalux-ready", (e) => console.log("ready:", e.detail.sha256));
// Optional demonstration file, fetched by the page itself (same origin):
const res = await fetch("/demo-files/sample.pdf");
await sender.prepare(await res.blob(), "sample.pdf");
```

The script has to come from the page's own origin, because the element restarts itself as a module
Worker and refuses to send without one. Your Content-Security-Policy must allow
`'wasm-unsafe-eval'` and a same-origin Worker; no `COOP` or `COEP` header is needed. Serve over
HTTPS so the element can keep the screen on. The bigger the element, the bigger the frame.

## What the element does

It emits exactly what the Android sender emits: FF1 with mixed state types, the settings of the
app's "Send" screen, LDPC codes 0 to 3, 50 ms per state. Before the first state it measures the
refresh rate (about a second of black screen). The frame is fitted to the element by the same
rule as on Windows and Android, `fit_surface`; the smallest area it accepts is 518 × 291
physical pixels.

The file comes from the visitor (picked or dropped) or from your script through
`prepare(blob, name)`. It is limited to 32 MiB because the whole file sits in the module's
memory, and it never leaves the browser.

There is no start method, on purpose. Only a real click from the visitor, on the button under the
flicker warning, starts the signal, and the button stays inactive for a second after the warning
appears. `stop()`, the stop button, a tap on the signal, Escape, leaving full screen, hiding the
tab, closing the page and removing the element all stop it; the canvas goes black inside the
event handler.

After a stop, "Start again" sends the same file under the same manifest (same id, same tag), with
the counter following the last state shown: the manifest depends only on the file's size,
SHA-256, Merkle root and name. A receiver that still holds the session of that file can therefore
carry on with it. This is read in the code and covered by native tests of the module (counter
carried on after a stop, states after a restart identical byte for byte to a fresh emission by
the Android app). A physical test saw it once, on 2026-12-20: the Android app (debug build,
Galaxy S24+) carried on receiving a 16 MiB file after a 12.7 s stop and the restart, without any
gesture, with an identical SHA-256. Stopping leaves full screen, so the restart runs inside the
page. A longer stop has not been tried. After an error, or once the element is removed, the file
has to be chosen again.

Attributes: `lang` (`fr`, `en`, `auto`), `src` (a file your site offers, fetched only on click),
`name`, `no-fullscreen`, `fill`. An app that already shows the page full screen, in an embedded
web view for instance, can write `<vorqalux-sender fill no-fullscreen>`: the element covers the
window and shows no full-screen button. Both attributes are in the code since the first release
of the element; neither has been tried in an embedded web view. The property `state` and the attribute `data-state` take the
values `idle`, `reading`, `preparing`, `ready`, `arming`, `sending`, `suspended`, `stopped`,
`error`. Events, all bubbling `CustomEvent`s: `vorqalux-progress`, `vorqalux-ready` (name, size,
SHA-256, manifest id), `vorqalux-state`, `vorqalux-start`, `vorqalux-stop` (with the reason) and
`vorqalux-error`.

## Browsers

Chrome 159 and Edge 160 ran the automatic checks headless; Chrome 159 did the physical tests.
Firefox, Safari and mobile browsers have not been tried. The browser features the element needs
are listed in `web/sender/README.md`; minimum browser versions have not been established. The
element needs a module Worker and has no fallback; a build for older engines, such as the browser
of a television, is postponed, because there is no such device to try it on.

Some browsers throttle `requestAnimationFrame`; a third-party source says Safari stays at 60 Hz on
a 120 Hz screen. The element measures the rate, never skips a state and counts the ones it had to
hold longer. If the browser scales the element (pinch zoom, a CSS transform), sending pauses until
pixels are exact again. Safari does not report an element's exact size in device pixels, so it
sends only when the computed size happens to be exact. There is no element full screen on iPhone.
Wide-gamut screens, HDR or night modes may change the grey levels; nobody has checked.

## Receiving in a browser

A prototype is in the repository, not published: the `<vorqalux-receiver>` element
(`web/receiver/`) and its WebAssembly module (`crates/web-rx`). It reads the camera through
`getUserMedia`, decodes in a Worker and asks for consent before writing the file. It receives end
to end in a headless Chrome with a fake camera (TEST). Under Node, on the development machine, a
3840 × 2160 image costs 60 to 93 ms of computation; nothing is measured on a phone. Saving the
received file was fixed on 2026-12-18 and has not been tried again on a real phone.
`web/receiver/README.md` is the reference for the prototype.

The reception module uses the decoding layers, not the crate `vorqalux-rx`, which does not build
for WebAssembly as it is. The Node test `crates/wasm-smoke` still rebuilds a 30 000-byte file from
FF1 images, in memory and without a camera.
