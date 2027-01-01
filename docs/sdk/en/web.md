# Web

With the `<vorqalux-sender>` element, a web page sends a file chosen by the visitor to a phone
running VORQALUX: four static files to serve, two tags in the page, nothing on the server side.
The element is in the main line of the repository since 2026-12-16 (`web/sender/`, module built
from `crates/web-tx`). Reception in a browser is an experimental prototype, online on
the Try page of vorqalux.com since 2026-12-28.

[Overview](index.md) · [Rust](rust.md) · [C and C++](c-cpp.md) · [Android](android.md) · Web ·
[Other platforms](other-platforms.md) · [Protocol](protocol.md) · [Reference](reference.md)

## Status

Emission is experimental, like the format it sends. On 2026-12-16 the element was tried against a
real phone: Chrome 159 on a laptop (3200 × 2000 panel at 120 Hz), Galaxy S24+ with the VORQALUX
app 0.3.1, held by hand. Files of 600 KiB and 8 MiB came through with the right SHA-256 from a
window; after the review fixes, a 1 MiB file came through in full screen in under 5 seconds, and
taps right after a stop did not restart the signal. One set of devices, single runs. The report is
`research/reports/WEB_premiers_essais.md`; `web/sender/README.md` is the reference for the element.

Published version: 0.4.0, since 2026-12-21, still experimental. The website vorqalux.com serves it
under `/demo/`, and its archive `vorqalux-sender-0.4.0.zip` is the GitHub release `web-v0.4.0` of
the public repository, with a download link on https://vorqalux.com/developers/#embed
(447,370 bytes, SHA-256 `5be6d20341d22ecd48a918badafb300da9e8900b46e53747806341512897c464`). The
phone tests above used version 0.3.0. With 0.4.0, on 2026-12-22, a Galaxy S24+ held by hand (app
0.3.4) received three files sent from the online page, once each, with the right SHA-256: 4 MiB in
Fast, 16 MiB after a stop and a new start, 4 MiB in Standard. The `webcam` speed has not been
received from a browser yet.

The receiver is online on the website, as an experimental prototype; it has no published archive (see
below). Two npm packages, `@vorqalux/tx` 0.4.0 and `@vorqalux/rx` 0.3.0, are prepared in the repository
(`web/npm/`) and not published.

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
memory, and it never leaves the browser. Since version 0.4.0, the Cancel button during
preparation keeps the element's Worker, so the next file can be prepared without network (tested
offline in a headless browser).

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

The `restart` field of `vorqalux-start` only covers an automatic restart within the same start
(size change, full screen and back, refresh rate change); it is `false` after "Start again", as
seen on 2026-12-20. To know whether a receiver can carry on, read the fields added in version
0.4.0: `counterContinued` (`true` once a state of this prepared file has been shown, so that the
counter follows it), `manifestId` (the same for every start of a prepared file) and `run` (1 for
the first start, 2 after the first "Start again"). At the `webcam` speed, a restart, a "Start
again" or a switch to full screen (the bar's Full screen button triggers a restart) begins again
with the same symbols as the previous emission (native test of the module): a receiver that
carries on gains new symbols only past what it had already received.

The `.js` and `.wasm` files of a version go together: the element checks the interface version of
the module when it loads (3 in version 0.4.0, 2 in 0.3.0). With a mismatched pair, for example a
`.wasm` file left in a cache, no file can be prepared and the page gets `vorqalux-error` with
`where: "init"` and the message "module : interface 2, 3 attendue" (in French). Replace both files
together.

Attributes: `lang` (`fr`, `en`, `auto`), `src` (a file your site offers, fetched only on click),
`name`, `speed`, `no-fullscreen`, `fill`. `speed` sets the speed ticked in advance: `standard`
(the default), `fast`, or, since version 0.4.0, `webcam`, which adds a third choice for a computer
webcam (program `c6:0x16`, the one the Android app sent to a laptop webcam on 2026-12-13); the
visitor can still pick another one. No webcam has received this speed from a browser: it is not
tested, and no rate is given for it. In a small area the shared fitting rule would replace
`c6:0` with 2-pixel cells, which the webcam of that session did not read: the element then refuses
the `webcam` speed. In the ready panel it says so and keeps the start buttons inactive while the
plan of the frame (or of the full screen, for the full-screen button) is refused. If the area
shrinks between the display of the panel and the click, the start is refused after the short
black refresh-rate measurement, before any state, with `vorqalux-error` (`where: "webcam-zone"`)
and no `vorqalux-stop`, back to the ready panel with the file kept; an automatic restart of a
running emission in such an area stops it with both events. When `c6:0` fits at a reduced module,
the panel says "For a webcam, use full screen." instead of "Faster in full screen." In full screen at 100 % scaling, 1280 × 720 is refused,
1280 × 800 to 1680 × 1050 give `c6:0` at a reduced module (7 to 10, never filmed by a webcam), and
1920 × 1080 and larger give `c6:0` at module 20 (table in `web/sender/README.md`). An app that already shows the page full screen, in an embedded
web view for instance, can write `<vorqalux-sender fill no-fullscreen>`: the element covers the
window and shows no full-screen button. Both attributes are in the code since the first release
of the element; neither has been tried in an embedded web view. The property `state` and the attribute `data-state` take the
values `idle`, `reading`, `preparing`, `ready`, `arming`, `sending`, `suspended`, `stopped`,
`error`. Events, all bubbling `CustomEvent`s: `vorqalux-progress`, `vorqalux-ready` (name, size,
SHA-256, manifest id), `vorqalux-state`, `vorqalux-start`, `vorqalux-lap`, `vorqalux-stop` (with
the reason) and `vorqalux-error`.

Since version 0.4.0, `vorqalux-lap` fires each time the carousel completes a lap, at the display
of the state that carries the last group of symbols of the lap. A lap gives every chunk the
quota of a whole 256 KiB chunk, (K + 2) × 1.1 symbols with K = 1,024, even for the last, shorter
chunk or for the single chunk of a small file. Android up to 0.3.4, iPhone 0.3.2 and Windows up to
0.3.1 still wait for the K symbols of the chunk, even for a small file:
nothing changes for them, and one lap received without loss is enough, with a 10 % margin. The
Windows application 0.3.2, the Android application 0.3.5 and the iPhone application 0.3.3 can rebuild a
small file earlier (ADR 0022): seen in simulation, and in a few takes with a webcam on 2026-12-23
([report](../../../research/reports/SEANCE_petits_contenus_2026-12-23.md), in French); on an
Android phone, small files were received that day, and no gain in time was measured, nor on an iPhone since. What is sent is the same in both
cases. Its `laps` field, also
the `laps` property, adds up the laps of a prepared file across stops, restarts and size changes;
a lap cut short by a stop is not counted. To stop after a number of real laps rather than after a
time, call `stop()` when `laps` reaches it. At the `webcam` speed, a lap that follows a restart
brings nothing new to a receiver that was already following until it goes past what had been sent
before, so `laps` then overstates what is new. At the other speeds, the symbols sent after a
restart are new, until the sequence of laps wraps around after a long emission (inferred from the
code, not tested). The count comes from the carousel itself; the percentage in the bar is an
estimate.

Since version 0.4.0, a host page can give its own texts with `setTexts({ ... })`: every text of
the element except the flashing-screen warning, with the placeholders `{name}`, `{max}`, `{n}`
and `{pct}`; `setTexts(null)` goes back to the built-in texts. The warning cannot be replaced: it
stays in French or English (French when `lang` starts with `fr`), is never empty and is shown next
to every start button before every start; the warning and the start buttons form one block kept
at the bottom of the visible panel; its buttons are at least 44 pixels high, and become compact
only when the block would not fit otherwise, so that it fits a 240-pixel-high element from 280
pixels wide with the longest accepted labels; a click is refused if the warning is not fully
visible, with a message in the panel and `vorqalux-error` (`where: "warning-hidden"`).
`setTexts` throws, and applies nothing, for the key `warn`, an unknown key, an empty text, a text
longer than the limit of its kind of key (40 characters for button labels, 200 for messages) or a
control or text-direction character. The list of keys and limits is in `web/sender/README.md`.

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

An experimental prototype is in the repository: the `<vorqalux-receiver>` element
(`web/receiver/`) and its WebAssembly module (`crates/web-rx`). Since 2026-12-28 it is online at
https://vorqalux.com/try/#receive, and only there. It reads the camera through
`getUserMedia`, decodes in a Worker and asks for consent before writing the file. It receives end
to end in a headless Chrome with a fake camera (TEST). Under Node, on the development machine, a
3840 × 2160 image costs 60 to 93 ms of computation; nothing is measured on a phone. Saving the
received file was fixed on 2026-12-18; no full reception with a real camera has been checked since. On 2027-01-01 the
operator reported one, of a 1 MiB file sent by the screen of a phone, in a browser on a PC with its webcam: no log, SHA-256 not
recorded, saving of the file not checked. On 2026-12-30, with the 1080p webcam of a PC filming the screen of a phone, it received at about 5 KiB/s
(MEASUREMENT, one take: 1,466 symbols of 256 bytes in the 74.5 s after the file was accepted, 18 % of a 2.1 MiB file in a minute and a half, stopped before
the end); the version of that morning received at about 2 KiB/s. On the preview, a line says whether the
reading is good, fair or poor; the preview of a camera facing the person is mirrored. The component needs Chrome or Edge 96, Firefox 114
or Safari 16.4 at least. With a computer webcam it changes the exposure and gain, keeps the original values in
the site's local storage, and gives them back.

Since 2026-12-23 the prototype follows the applications on two points, tried only in a headless
Chrome with a fake camera (TEST), on no device. A small file is rebuilt without waiting for a whole
chunk ([ADR 0022](../../adr/0022-petits-contenus-bourrage-connu.md), in French). A received text or
link is shown as such, recognised by the same core rule as on Android and Windows
([ADR 0019](../../adr/0019-textes-et-liens-partages.md), in French): "Copy", or "Open the link" in a
new tab, on a click only; the file can still be saved. The module interface became 2 that day and is
3 since 2026-12-28: replace the `.js` and the `.wasm` together; attributes and events do not change.

`web/receiver/README.md` is the reference for the prototype.

The reception module uses the decoding layers, not the crate `vorqalux-rx`, which does not build
for WebAssembly as it is. The Node test `crates/wasm-smoke` still rebuilds a 30 000-byte file from
FF1 images, in memory and without a camera.
