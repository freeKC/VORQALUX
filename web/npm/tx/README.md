# @vorqalux/tx

`<vorqalux-sender>` shows a file on the screen as a sequence of images; the VORQALUX application on a phone
("Receive") reads them with its camera. The file stays in the browser: nothing is uploaded.

**Status: experimental, 0.x.** Received on one phone model so far (Galaxy S24+), from Chrome on a laptop.
Firefox and Safari have not been tried. Files of 32 MiB at most.

## Use

Copy `vorqalux-sender.js` and `vorqalux-sender.wasm` from this package into one folder of your site, then:

```html
<script type="module" src="vorqalux-sender.js"></script>
<vorqalux-sender lang="auto"></vorqalux-sender>
```

To send a file of your site, add its address and name:

```html
<vorqalux-sender lang="auto" src="sample.txt" name="sample.txt"></vorqalux-sender>
```

The signal flashes. The element shows a warning, and only a click of the visitor starts it.

## Serving the files

- **Same origin as the page.** The component starts itself again as a module Worker, which browsers refuse
  for a script of another origin. Loading it straight from a CDN (jsDelivr, unpkg) does not work.
- The two files stay side by side, unchanged and from the same version: the script loads
  `vorqalux-sender.wasm` next to itself (`import.meta.url`).
- **Do not merge the script into a bundle**: its Worker has to load this very file. With a bundler, copy the two
  files as static assets, outside the bundle. They can be resolved as
  `@vorqalux/tx/vorqalux-sender.js` and `@vorqalux/tx/vorqalux-sender.wasm`.
- Serve `.wasm` with the type `application/wasm`, over HTTPS or HTTP; a page opened as a local file
  (`file://`) does not work. No COOP or COEP header is needed.
- With a Content-Security-Policy, `script-src` needs `'wasm-unsafe-eval'`, and the page's own origin must be
  allowed by `connect-src` and `worker-src`.

## More

- Attributes, methods and events: <https://github.com/freeKC/VORQALUX/blob/main/docs/sdk/en/web.md>
- Receiving in a browser: `@vorqalux/rx`, a prototype
- Project: <https://vorqalux.com>, contact helpdesk@aprogsys.com

Licence: Apache-2.0. Copyright 2026 APROGSYS. Third-party notices: `vorqalux-sender-notice.txt`.
