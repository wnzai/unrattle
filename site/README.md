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
node site/playground/pack.mjs tests/fixtures/official/first_programs/word_frequency "$site_output/playground/pkg/word_frequency-rs.zip"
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
`id-token: write`. It runs on manual dispatch or on pushes to `main` that touch
the site, demo or preview images. Enable Pages with "GitHub Actions" as the
source in the repository settings first. This repository does not claim a live
deployment until that workflow has run successfully.

## Brand assets

The current art in `docs/assets/` uses the supplied Image 2.5 icon and both hero images. The site uses the flat SVG mark at small sizes. The READMEs still use the PNG artwork. The 1280×640 social preview combines the dark artwork with typeset text. Older SVGs remain available for existing links. The legacy `export.sh` script would overwrite current PNGs.

The Playground GIF records the real local page in headless Chrome, including a ZIP download. Rebuild the terminal GIF from real CLI output with `sh scripts/brand/gif.sh target/release/unrattle <agg>`.
