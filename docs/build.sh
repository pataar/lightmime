#!/usr/bin/env bash
# Build the site into docs/book: the landing page (docs/site) at /, the mdbook at /docs/, a sitemap, and stubs that
# send the book's old URLs (/<page>.html, before it moved to /docs/) on to their new place.
set -euo pipefail

command -v cwebp >/dev/null || { echo "build.sh needs cwebp (package webp or libwebp)" >&2; exit 1; }
cd "$(dirname "$0")"
site_url=https://lightmime.pataar.nl

rm -rf book
mdbook build
cp -r site/. book/
# The landing page shows the current release, so a visitor sees it is maintained. The changelog dates it; a version
# without an entry yet (a bump not released) shows no date.
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' ../crates/lightmime/Cargo.toml | head -n1)
release_date=$(sed -n "s/^## \[$version\].* - \([0-9-]*\)$/\1/p" ../CHANGELOG.md | head -n1)
if [ -n "$release_date" ]; then
    release_date_text=$(date -u -d "$release_date" '+%-d %B %Y')
else
    release_date_text="soon"
fi
sed -i -e "s/@VERSION@/$version/g" -e "s/@RELEASE_DATE@/$release_date/g" \
    -e "s/@RELEASE_DATE_TEXT@/$release_date_text/g" book/index.html
# GitHub Pages serves only the root 404.html; the book's version loads its assets from /docs/.
cp book/docs/404.html book/
# mdbook fingerprints its copy of the favicon; the landing page needs a stable URL.
cp theme/favicon.svg book/
# The window screenshot is the landing page's largest paint; lossless WebP is a quarter of the PNG's size. The PNGs
# stay for the README, the docs and software centres.
for shot in book/docs/images/window-*.png; do
    cwebp -quiet -lossless -z 9 "$shot" -o "${shot%.png}.webp"
done

pages=$(cd book/docs && ls -- *.html | grep -vx -e 404.html -e index.html -e print.html -e toc.html)

# mdbook gives every page the book's description and a "<chapter> - lightmime" title. Search results and link previews
# show these, so each page states its own on its first lines, as `<!-- title: … -->` and `<!-- description: … -->`,
# and gets a canonical URL.
for source in src/*.md; do
    name=$(basename "$source" .md)
    [ "$name" != SUMMARY ] || continue
    title=$(sed -n '1,5s/^<!-- title: \(.*\) -->$/\1/p' "$source")
    description=$(sed -n '1,5s/^<!-- description: \(.*\) -->$/\1/p' "$source")
    if [ -z "$title" ] || [ -z "$description" ] || [[ "$title$description" == *[\"\<\>\&\|\\]* ]]; then
        echo "$source: needs <!-- title: ... --> and <!-- description: ... --> on its first lines, without \" < > & | \\" >&2
        exit 1
    fi
    url=$site_url/docs/$name.html
    [ "$name" != index ] || url=$site_url/docs/
    sed -i -e "s|<title>.*</title>|<title>$title</title>|" \
        -e "s|<meta property=\"og:title\" content=\"[^\"]*\">|<meta property=\"og:title\" content=\"$title\">|" \
        -e "s|<meta property=\"og:description\" content=\"[^\"]*\">|<meta property=\"og:description\" content=\"$description\">|" \
        -e "s|<meta name=\"description\" content=\"[^\"]*\">|<meta name=\"description\" content=\"$description\">|" \
        -e "s|<meta property=\"og:type\" content=\"website\">|<link rel=\"canonical\" href=\"$url\">\n        <meta property=\"og:url\" content=\"$url\">\n        &|" \
        "book/docs/$name.html"
done

for page in $pages; do
    cat >"book/$page" <<EOF
<!doctype html>
<html lang="en">
<meta charset="utf-8">
<title>Moved to /docs/$page</title>
<meta name="robots" content="noindex">
<link rel="canonical" href="$site_url/docs/$page">
<meta http-equiv="refresh" content="0; url=/docs/$page">
<script>location.replace("/docs/$page" + location.hash)</script>
<p>This page moved to <a href="/docs/$page">/docs/$page</a>.</p>
</html>
EOF
done

{
    echo '<?xml version="1.0" encoding="UTF-8"?>'
    echo '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">'
    echo "  <url><loc>$site_url/</loc></url>"
    echo "  <url><loc>$site_url/docs/</loc></url>"
    for page in $pages; do
        echo "  <url><loc>$site_url/docs/$page</loc></url>"
    done
    echo '</urlset>'
} >book/sitemap.xml
