# Static site

`site/index.html` uses same-origin CSS, JavaScript and images. Both pages
support `?lang=en|zh-CN|zh-TW|ja|ko|es|de|fr` and store explicit choices in
`unrattle-lang`. No third-party fonts or analytics are loaded. It links to the
offline demo at `demo/` and to the public GitHub repository.

## Preview locally

Stage the page with the demo and preview images, the same layout the Pages
workflow publishes:

```sh
site_output=$(mktemp -d)
mkdir -p "$site_output/demo" "$site_output/assets"
sh scripts/build-wasm.sh
cp -R site/playground "$site_output/"
mkdir -p "$site_output/word_frequency"
cp -R tests/fixtures/official/first_programs/word_frequency/src "$site_output/word_frequency/"
node site/playground/pack.mjs "$site_output/word_frequency" "$site_output/playground/pkg/word_frequency-rs.zip"
cp site/home.css site/home.js site/stage.js site/language.js site/index.html site/favicon.svg site/favicon.ico site/apple-touch-icon.png "$site_output/"
cp demo/index.html "$site_output/demo/"
cp docs/assets/hero-*.webp docs/assets/playground-demo.gif docs/assets/playground*.png docs/assets/social-preview.svg docs/assets/social-preview.png \
   docs/assets/hero.svg docs/assets/hero-dark.svg docs/assets/terminal.svg docs/assets/terminal.gif "$site_output/assets/"
python3 -m http.server 8000 --directory "$site_output"
```

Open `http://localhost:8000/`. All in-page links are relative, so the site also
works under a GitHub Pages project path.

## GitHub Pages

[`.github/workflows/pages.yml`](../.github/workflows/pages.yml) stages the same
files and deploys them with the official `actions/configure-pages`,
`actions/upload-pages-artifact` and `actions/deploy-pages` actions. The build job
only reads the repository; the deploy job alone gets `pages: write` and
`id-token: write`. Enable Pages with "GitHub Actions" as the source
in the repository settings.

**After publishing each stable GitHub Release**, run the workflow from
`main` with the latest public tag. Replace `v0.6.34` with the new tag.

```sh
gh workflow run pages.yml --ref main -f tag=v0.6.34
```

Publishing a release or pushing a tag does not trigger this workflow.
The tag input selects the release commit even if `main` has moved on.
Relevant pushes to `main` and manual runs without a tag check the current
commit instead. Both the commit and the Cargo version must match the
latest stable release before the site builds. Check that both `deploy`
and `deploy-cloudflare` succeeded. A green workflow with skipped jobs
leaves both sites unchanged.

## Missing paths and caching

`scripts/stage-site.sh` builds the artifact that `pages.yml` deploys and
`ci.yml` tests. It includes a root `404.html`, so Cloudflare Pages answers every
missing path with HTTP 404 instead of its single-page-app fallback (200 with
`index.html`). Cloudflare also applies matching `_headers` rules to 404
responses, so `_headers` has no `/v/*` splat. `scripts/hash-site-assets.py`
writes one exact `immutable` rule for each hashed file it creates. A missing
`/v/...` or `/playground/v/...` URL matches none of them, and Cloudflare sends
it with `Cache-Control: no-store`. `site/playground/tests/headers.mjs` checks
these rules.

`404.html` inlines its style, script and icon, so it renders correctly at any
depth. Its CSP hashes are checked by `headers.mjs`. The Service Worker
downloads and validates the whole shell before writing anything. It rejects
non-200 responses and redirects for JS/CSS/WASM. JS must have a JavaScript
MIME type and CSS must be `text/css`. The whole body is read, and after any
BOM and leading whitespace it must be non-empty and must not start with `<`.
WASM must be `application/wasm` (or `application/octet-stream`) and must pass
`WebAssembly.validate`. A bad release
therefore never replaces a working offline cache
(`site/playground/tests/poisoning.pw.mjs`).

## Brand assets

The current art in `docs/assets/` uses the supplied Image 2.5 icon and both hero images. The site uses the flat SVG mark at small sizes. The READMEs still use the PNG artwork. The 1280×640 social preview combines the dark artwork with typeset text. Older SVGs remain available for existing links. The legacy `export.sh` script would overwrite current PNGs.

The Playground GIF records the real local page in headless Chrome, including a ZIP download. Rebuild the terminal GIF from real CLI output with `sh scripts/brand/gif.sh target/release/unrattle <agg>`.
