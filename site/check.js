// Checks the static site before deploying. No dependencies; run: node site/check.js
const fs = require("node:fs");
const path = require("node:path");

const site = __dirname;
const dir = path.join(site, "public");
const fail = (why) => {
  console.error(`site: ${why}`);
  process.exit(1);
};

const files = ["404.html", "barlow-400.woff", "barlow-500.woff", "barlow-600.woff", "barlow-license.txt", "favicon.svg", "index.html", "lazy.js", "logo-white.svg", "privacy.html", "riot.txt", "style.css"]
  .map((name) => `hexlite/${name}`).concat("riot.txt", "_headers", "_redirects");
let bytes = 0;
const size = (name) => {
  const file = path.join(dir, name);
  if (!fs.existsSync(file)) fail(`missing ${name}`);
  bytes += fs.statSync(file).size;
  return fs.statSync(file).size;
};
for (const name of files) {
  const limit = (name.endsWith(".woff") ? 64 : 32) * 1024;
  if (size(name) > limit) fail(`${name} is over ${limit} bytes`);
}
// The windows on the page, made by tools/site-app.js.
const app = fs.readFileSync(path.join(dir, "hexlite/app/index.html"), "utf8");
size("hexlite/app/index.html");
for (const [, name] of app.matchAll(/(?:src|href)="([^"]+)"/g)) size(`hexlite/app/${name}`);
// Their pictures, made by tools/site-images.js.
const pictures = fs.readdirSync(path.join(dir, "hexlite/img"), { recursive: true }).filter((name) => /\.(webp|png)$/.test(name));
for (const name of pictures) if (size(`hexlite/img/${name}`) > 96 * 1024) fail(`${name} is too large: run node tools/site-images.js`);
if (pictures.length < 50) fail("the pictures are missing: run node tools/site-images.js");
if (bytes > 1536 * 1024) fail(`public is ${bytes} bytes, limit is ${1536 * 1024}`);

const required = {
  "index.html": [
    'hexlite was created under Riot Games\' "Legal Jibber Jabber" policy using assets owned by Riot Games. Riot Games does not endorse or sponsor this project.',
    "hexlite isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.",
    'href="https://op.gg"',
    'href="/hexlite/privacy"',
  ],
  "privacy.html": ['href="/hexlite/"', "%LOCALAPPDATA%\\hexlite", "OP.GG", "IP address"],
  "404.html": ['href="/hexlite/"'],
};
for (const [name, texts] of Object.entries(required)) {
  const html = fs.readFileSync(path.join(dir, "hexlite", name), "utf8");
  for (const text of texts) if (!html.includes(text)) fail(`${name} is missing: ${text.slice(0, 60)}`);
  if (/<script\b/i.test(html.replace('<script src="/hexlite/lazy.js" defer></script>', ""))) fail(`${name} must not contain scripts`);
  if (/<style\b|\sstyle=/i.test(html)) fail(`${name} should keep its styles in style.css`);
  if (/(?:src|href)\s*=\s*["'](?:https?:)?\/\//i.test(html.replace(/href="https:\/\/op\.gg"/g, ""))) fail(`${name} should only link out to OP.GG`);
}
// The download is only there in a deploy after a release (tools/release.js), and then all of it is.
// The program itself isn't here: it is far too big for a file in this folder, so download.js hands it
// out of R2 and only the small checksum sits beside the page.
const home = fs.readFileSync(path.join(dir, "hexlite/index.html"), "utf8");
const kept = ["hexlite.exe.sha256", "hexlite.exe.sha256.sig", "version.json"];
const release = kept.filter((name) => fs.existsSync(path.join(dir, "hexlite", name)));
if (home.includes('href="/hexlite/hexlite.exe"') ? release.length < kept.length : release.length || !home.includes("Not out yet")) fail(`the download button and the files don't belong together: ${release.join(", ") || "no files"}`);
if (fs.readdirSync(path.join(dir, "hexlite")).some((name) => name.endsWith(".exe"))) fail("a program is in the site's own files: it goes to R2, or the deploy stops at Cloudflare's 25 MiB");

if (/url\(\s*["']?(?:https?:)?\/\//i.test(fs.readFileSync(path.join(dir, "hexlite/style.css"), "utf8"))) fail("style.css must not load remote files");

const headers = fs.readFileSync(path.join(dir, "_headers"), "utf8");
for (const name of ["Content-Security-Policy", "X-Content-Type-Options", "Cache-Control"]) {
  if (!headers.includes(name)) fail(`_headers is missing ${name}`);
}

const config = fs.readFileSync(path.join(site, "wrangler.toml"), "utf8");
for (const name of ['name = "hexlite-site"', 'main = "./download.js"', 'binding = "ASSETS"', 'binding = "DOWNLOADS"', 'bucket_name = "hexlite-downloads"', 'pattern = "gspil.dev/hexlite*"', 'pattern = "hexlite.gspil.dev"', 'pattern = "hexlite.gspil.dev/*"', 'directory = "./public"']) {
  if (!config.includes(name)) fail(`wrangler.toml is missing ${name}`);
}
// What download.js comes here for. A name it doesn't know goes to the site's own files instead.
const worker = fs.readFileSync(path.join(site, "download.js"), "utf8");
for (const name of ['"/hexlite/hexlite.exe": "hexlite.exe"']) if (!worker.includes(name)) fail(`download.js doesn't hand out ${name}`);
// The download's name is written in each step that passes it on: one that differs is a 404 for players.
for (const [file, text] of [
  ["tools/release.js", "const EXE = 'hexlite.exe'"],
  [".github/workflows/release.yml", "sign target/dist/hexlite.exe"],
  [".github/workflows/deploy-site.yml", "hexlite-downloads/hexlite.exe --file site/staged/hexlite.exe"],
  [".github/workflows/smoke.yml", "https://gspil.dev/hexlite/hexlite.exe"],
]) if (!fs.readFileSync(path.join(site, "..", file), "utf8").includes(text)) fail(`${file} no longer has: ${text}`);

console.log(`site ok: ${bytes} bytes uncompressed`);
