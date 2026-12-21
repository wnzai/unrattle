# Static site

`site/index.html` is a single self-contained page: CSS and SVG are inline, and it
loads no fonts, scripts, analytics or other network resources. It links to the
offline demo at `demo/` and to the public GitHub repository.

## Preview locally

Stage the page with the demo and preview images, the same layout the Pages
workflow publishes:

```sh
site_output=$(mktemp -d)
mkdir -p "$site_output/demo" "$site_output/assets"
cp site/index.html "$site_output/"
cp demo/index.html "$site_output/demo/"
cp docs/assets/social-preview.svg docs/assets/social-preview.png "$site_output/assets/"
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

## Preview images

`docs/assets/social-preview.svg` is the 1280×640 source for the GitHub social
preview. `docs/assets/social-preview.png` is rendered from it locally with a
headless browser. Upload the PNG under Settings → General → Social preview.
