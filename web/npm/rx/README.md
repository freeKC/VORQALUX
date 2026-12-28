# @vorqalux/rx

`<vorqalux-receiver>` opens the camera, films a screen that shows a VORQALUX signal and rebuilds the file in
the browser. No camera image and no byte of the file is sent to a server.

**Status: experimental prototype, 0.x.** The automatic checks receive files in a headless Chrome with a fake
camera. Reception on a real phone is not validated. Files of 32 MiB at most.

## Use

Copy `vorqalux-receiver.js` and `vorqalux-receiver.wasm` from this package into one folder of your site, then:

```html
<script type="module" src="vorqalux-receiver.js"></script>
<vorqalux-receiver lang="en"></vorqalux-receiver>
```

The visitor opens the camera, accepts the file (its name and size are shown first) and saves it. Each of these
needs a real click.

## Serving the files

- **HTTPS**, or `http://localhost`: browsers give no camera to other pages. If the site sends a
  `Permissions-Policy` header, it must allow `camera=(self)`.
- **Same origin as the page.** The component starts itself again as a module Worker, which browsers refuse
  for a script of another origin. Loading it straight from a CDN (jsDelivr, unpkg) does not work.
- The two files stay side by side, unchanged and from the same version: the script loads
  `vorqalux-receiver.wasm` next to itself (`import.meta.url`).
- **Do not merge the script into a bundle**: its Worker has to load this very file. With a bundler, copy the two
  files as static assets, outside the bundle. They can be resolved as
  `@vorqalux/rx/vorqalux-receiver.js` and `@vorqalux/rx/vorqalux-receiver.wasm`.
- Serve `.wasm` with the type `application/wasm`. No COOP or COEP header is needed.
- With a Content-Security-Policy, `script-src` needs `'wasm-unsafe-eval'`, and the page's own origin must be
  allowed by `connect-src` and `worker-src`. Forbid other sites to frame the page (`frame-ancestors`).

## More

- Attributes, methods and events (in French):
  <https://github.com/freeKC/VORQALUX/blob/main/web/receiver/README.md>
- Sending from a web page: `@vorqalux/tx`
- Project: <https://vorqalux.com>, contact helpdesk@aprogsys.com

Licence: Apache-2.0. Copyright 2026 APROGSYS. Third-party notices: `vorqalux-receiver-notice.txt`.
