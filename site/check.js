// Checks the static site before deploying. No dependencies; run: node site/check.js
const fs = require("node:fs");
const path = require("node:path");

const site = __dirname;
const dir = path.join(site, "public");
const fail = (why) => {
  console.error(`site: ${why}`);
  process.exit(1);
};

const files = ["hexlite/index.html", "hexlite/404.html", "hexlite/favicon.svg", "hexlite/riot.txt", "riot.txt", "_headers", "_redirects"];
let bytes = 0;
for (const name of files) {
  const file = path.join(dir, name);
  if (!fs.existsSync(file)) fail(`missing ${name}`);
  const size = fs.statSync(file).size;
  bytes += size;
  if (size > 32 * 1024) fail(`${name} is ${size} bytes, limit is ${32 * 1024}`);
}
if (bytes > 64 * 1024) fail(`public is ${bytes} bytes, limit is ${64 * 1024}`);

const html = fs.readFileSync(path.join(dir, "hexlite/index.html"), "utf8");
const required = [
  'hexlite was created under Riot Games\' "Legal Jibber Jabber" policy using assets owned by Riot Games. Riot Games does not endorse or sponsor this project.',
  'id="privacy"',
  'id="legal"',
  'id="what"',
  'id="light"',
  "%LOCALAPPDATA%\\hexlite",
  "No browser, no overlay, no account",
  "no public download yet",
];
for (const text of required) if (!html.includes(text)) fail(`index.html is missing: ${text.slice(0, 60)}`);
if (/<script\b/i.test(html)) fail("index.html must not contain scripts");
if (/<link[^>]+rel=["']?stylesheet/i.test(html)) fail("index.html should not load external stylesheets");
if (/(?:src|href)\s*=\s*["'](?:https?:)?\/\//i.test(html.replace(/href="https:\/\/op\.gg"/g, ""))) {
  fail("index.html should only link out to OP.GG");
}
if (/url\(\s*["']?https?:/i.test(html)) fail("index.html must not load remote assets");

const headers = fs.readFileSync(path.join(dir, "_headers"), "utf8");
for (const name of ["Content-Security-Policy", "X-Content-Type-Options", "Cache-Control"]) {
  if (!headers.includes(name)) fail(`_headers is missing ${name}`);
}

const config = fs.readFileSync(path.join(site, "wrangler.toml"), "utf8");
for (const name of ['name = "hexlite-site"', 'pattern = "gspil.dev/hexlite*"', 'pattern = "hexlite.gspil.dev"', 'pattern = "hexlite.gspil.dev/*"', 'directory = "./public"']) {
  if (!config.includes(name)) fail(`wrangler.toml is missing ${name}`);
}

console.log(`site ok: ${files.length} files, ${bytes} bytes uncompressed`);
