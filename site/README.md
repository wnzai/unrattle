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
cp site/home.css site/home.js site/language.js site/index.html site/favicon.svg site/favicon.ico site/apple-touch-icon.png "$site_output/"
cp demo/index.html "$site_output/demo/"
cp docs/assets/playground*.png docs/assets/social-preview.svg docs/assets/social-preview.png \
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
`id-token: write`. It runs on manual dispatch or on pushes to `main` that touch
the site, demo or preview images. Enable Pages with "GitHub Actions" as the
source in the repository settings first. This repository does not claim a live
deployment until that workflow has run successfully.

## Brand assets

All images are under `docs/assets/`. The SVGs are hand-written; the scripts in
`scripts/brand/` generate or export the rest.

| File | What it is | Made by |
| --- | --- | --- |
| `logo-mark.svg` | Icon only: two rattle segments and a forward chevron, on a dark tile so it reads on any background | hand-written |
| `logo.svg`, `logo-dark.svg` | Icon and wordmark for light and dark backgrounds | hand-written |
| `logo-mark-{16,32,48,180,512}.png`, `logo.png`, `logo-dark.png`, `favicon.ico` | Raster exports | `sh scripts/brand/export.sh` |
| `hero.svg`, `hero-dark.svg` | Upstream `word_frequency` source next to the converter's real output, plus measured numbers | `python3 -I scripts/brand/hero.py target/release/unrattle` |
| `terminal.gif` | Animated terminal session (README and site), rendered by [agg](https://github.com/asciinema/agg) from `terminal.cast` | `sh scripts/brand/gif.sh target/release/unrattle <agg>` |
| `terminal.cast`, `terminal.svg` | The same real command output as an asciicast and as a static SVG | `scripts/brand/terminal.py`, run by `gif.sh` |
| `social-preview.svg`, `social-preview.png` | 1280×640 GitHub social preview | hand-written SVG, PNG from `export.sh` |

Colors: rust orange `#e8692c` in the mark, `#b4470f` on light and `#f08a4b` on
dark for text; cream `#efe3cf`; ink `#17191d`. The mark deliberately avoids the
Rust gear logo and any Anthropic mark.

Upload `docs/assets/social-preview.png` under Settings → General → Social preview.
The PNG is rendered by `export.sh` with headless Chrome. The earlier
`demo/social-preview.*` images are kept for existing links.
