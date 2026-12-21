# Deploy the static site

Stage the landing page and existing demo together. The demo is a static walkthrough with captured output.

```sh
site_output=$(mktemp -d)
cp site/index.html site/styles.css "$site_output/"
mkdir "$site_output/demo"
cp demo/index.html "$site_output/demo/"
python3 -m http.server 8000 --directory "$site_output"
```

Preview the site at `http://localhost:8000/`. Publish the contents of the staging directory to the root of any static site or to a project path on GitHub Pages. For GitHub Pages, the directory can be uploaded as a Pages artifact with GitHub Actions. The relative demo and stylesheet links work under a project path. The source and documentation links target the public repository's `main` branch and depend on the corresponding files being present there.
