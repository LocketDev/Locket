// Checks the static site before deploying. No dependencies; run: node site/check.js
const fs = require("node:fs");
const path = require("node:path");

const site = __dirname;
const dir = path.join(site, "public");
const fail = (why) => {
  console.error(`site: ${why}`);
  process.exit(1);
};

const files = ["404.html", "alternatives.html", "barlow-400.woff", "barlow-500.woff", "barlow-600.woff", "barlow-license.txt", "favicon.svg", "index.html", "lazy.js", "og.jpg", "privacy.html", "riot.txt", "robots.txt", "sitemap.xml", "style.css"]
  .map((name) => `locket/${name}`).concat("riot.txt", "robots.txt", "_headers", "_redirects");
let bytes = 0;
const size = (name) => {
  const file = path.join(dir, name);
  if (!fs.existsSync(file)) fail(`missing ${name}`);
  const s = fs.statSync(file).size;
  bytes += s;
  return s;
};
for (const name of files) {
  const limit = (name.endsWith(".woff") ? 64 : name.endsWith(".jpg") ? 256 : 32) * 1024;
  if (size(name) > limit) fail(`${name} is over ${limit} bytes`);
}
// The windows on the page, made by tools/site-app.js.
const app = fs.readFileSync(path.join(dir, "locket/app/index.html"), "utf8");
size("locket/app/index.html");
for (const [, name] of app.matchAll(/(?:src|href)="([^"]+)"/g)) size(`locket/app/${name}`);
// Their pictures, made by tools/site-images.js.
const pictures = fs.readdirSync(path.join(dir, "locket/img"), { recursive: true }).filter((name) => /\.(webp|png)$/.test(name));
for (const name of pictures) if (size(`locket/img/${name}`) > 96 * 1024) fail(`${name} is too large: run node tools/site-images.js`);
if (pictures.length < 50) fail("the pictures are missing: run node tools/site-images.js");
// Everyone's art for the app, made by tools/site-art.js just before a deploy. Not part of the page, so not of its size.
if (process.argv[2] === "art") {
  const art = path.join(dir, "locket/art"), all = fs.existsSync(art) ? fs.readdirSync(art) : [];
  if (all.length < 170) fail(`only ${all.length} arts: run node tools/site-art.js`);
  for (const name of all) if (fs.statSync(path.join(art, name)).size > 96 * 1024) fail(`art/${name} is too large`);
}
if (bytes > 1536 * 1024) fail(`public is ${bytes} bytes, limit is ${1536 * 1024}`);

const required = {
  "index.html": [
    'Locket was created under Riot Games\' "Legal Jibber Jabber" policy using assets owned by Riot Games. Riot Games does not endorse or sponsor this project.',
    "Locket isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.",
    'href="https://op.gg"',
    'href="/locket/privacy"',
    'href="https://github.com/LocketDev/Locket"',
  ],
  "privacy.html": ['href="/locket/"', "%LOCALAPPDATA%\\locket", "OP.GG", "IP address"],
  "alternatives.html": [
    'Locket was created under Riot Games\' "Legal Jibber Jabber" policy using assets owned by Riot Games. Riot Games does not endorse or sponsor this project.',
    "Locket isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc. OP.GG doesn't endorse Locket either.",
    'href="https://op.gg"',
    'href="/locket/privacy"',
    'href="/locket/"',
    'href="https://github.com/LocketDev/Locket"',
  ],
  "404.html": ['href="/locket/"'],
};
for (const [name, texts] of Object.entries(required)) {
  const html = fs.readFileSync(path.join(dir, "locket", name), "utf8");
  for (const text of texts) if (!html.includes(text)) fail(`${name} is missing: ${text.slice(0, 60)}`);
  if (/<script\b/i.test(html.replace('<script src="/locket/lazy.js" defer></script>', "").replace(/<script type="application\/ld\+json">[\s\S]*?<\/script>/g, ""))) fail(`${name} must not contain scripts`);
  if (/<style\b|\sstyle=/i.test(html)) fail(`${name} should keep its styles in style.css`);
  if (/(?:src|href)\s*=\s*["'](?:https?:)?\/\//i.test(html.replace(/<link rel="canonical" href="https:\/\/gspil\.dev\/locket\/[^"]*">/g, "").replace(/href="https:\/\/op\.gg"/g, "").replace(/href="https:\/\/github\.com\/LocketDev\/Locket(?:\/releases\/tag\/v\d+\.\d+\.\d+)?"/g, ""))) fail(`${name} should only link out to OP.GG and GitHub`);
}
const sitemap = fs.readFileSync(path.join(dir, "locket/sitemap.xml"), "utf8");
for (const url of ["https://gspil.dev/locket/", "https://gspil.dev/locket/alternatives", "https://gspil.dev/locket/privacy"])
  if (!sitemap.includes(`<loc>${url}</loc>`)) fail(`sitemap.xml is missing: ${url}`);
// The app on the page says the version that's built.
const version = fs.readFileSync(path.join(site, "../Cargo.toml"), "utf8").match(/^version = "([\d.]+)"/m)[1];
if (!fs.readFileSync(path.join(dir, "locket/app/ui.js"), "utf8").includes(`line('Locket ${version}'`)) fail("the app on the page says another version: run node tools/logo.js, then node tools/site-app.js");
// The download is only there in a deploy after a release (tools/release.js), and then all of it is.
// The program itself isn't here: it is far too big for a file in this folder, so download.js hands it
// out of R2 and only the small checksum sits beside the page.
const home = fs.readFileSync(path.join(dir, "locket/index.html"), "utf8");
const kept = ["locket.exe.sha256", "locket.exe.sha256.sig", "version.json"];
const release = kept.filter((name) => fs.existsSync(path.join(dir, "locket", name)));
if (home.includes('href="/locket/locket.exe"') ? release.length < kept.length : release.length || !home.includes("Not out yet")) fail(`the download button and the files don't belong together: ${release.join(", ") || "no files"}`);
if (fs.readdirSync(path.join(dir, "locket")).some((name) => name.endsWith(".exe"))) fail("a program is in the site's own files: it goes to R2, or the deploy stops at Cloudflare's 25 MiB");

if (!fs.readFileSync(path.join(dir, "locket/robots.txt"), "utf8").includes("Sitemap: https://gspil.dev/locket/sitemap.xml")) fail("locket/robots.txt is missing: Sitemap: https://gspil.dev/locket/sitemap.xml");

if (/url\(\s*["']?(?:https?:)?\/\//i.test(fs.readFileSync(path.join(dir, "locket/style.css"), "utf8"))) fail("style.css must not load remote files");

const headers = fs.readFileSync(path.join(dir, "_headers"), "utf8");
for (const name of ["Content-Security-Policy", "X-Content-Type-Options", "Cache-Control"]) {
  if (!headers.includes(name)) fail(`_headers is missing ${name}`);
}

const config = fs.readFileSync(path.join(site, "wrangler.toml"), "utf8");
for (const name of ['name = "locket-site"', 'main = "./download.js"', 'binding = "ASSETS"', 'binding = "DOWNLOADS"', 'bucket_name = "locket-downloads"', 'pattern = "gspil.dev/locket*"', 'pattern = "locket.gspil.dev"', 'pattern = "locket.gspil.dev/*"', 'directory = "./public"']) {
  if (!config.includes(name)) fail(`wrangler.toml is missing ${name}`);
}
// What download.js comes here for. A name it doesn't know goes to the site's own files instead.
const worker = fs.readFileSync(path.join(site, "download.js"), "utf8");
if (!worker.includes('"/locket/locket.exe": "locket.exe"')) fail(`download.js doesn't hand out "/locket/locket.exe": "locket.exe"`);
// The download's name is written in each step that passes it on: one that differs is a 404 for players.
for (const [file, text] of [
  ["tools/release.js", "const EXE = 'locket.exe'"],
  [".github/workflows/release.yml", "sign target/dist/locket.exe"],
  [".github/workflows/deploy-site.yml", '"locket-downloads/$sum.exe" --file site/staged/locket.exe'],
  ["site/download.js", "`${sum}.exe`"],
  [".github/workflows/smoke.yml", "https://gspil.dev/locket/locket.exe"],
]) if (!fs.readFileSync(path.join(site, "..", file), "utf8").includes(text)) fail(`${file} no longer has: ${text}`);

console.log(`site ok: ${bytes} bytes uncompressed`);
