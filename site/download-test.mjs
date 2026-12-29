// What download.js answers, against a stand-in for R2. Run: node site/download-test.mjs
import assert from "node:assert";
import fs from "node:fs";

const source = fs.readFileSync(new URL("./download.js", import.meta.url));
const worker = (await import(`data:text/javascript;base64,${source.toString("base64")}`)).default;
const file = "MZ0123456789", etag = '"new"', sum = "ab".repeat(32);
let list = `${sum}  locket.exe\n`; // The site's own checksum file, or null before the first release.
const env = {
  ASSETS: { fetch: (r) => !r.url.endsWith(".sha256") ? new Response("page") : list ? new Response(list) : new Response("no such page", { status: 404 }) },
  DOWNLOADS: {
    async get(key, { range, onlyIf } = {}) {
      if (key != `${sum}.exe`) return null;
      const object = { size: file.length, httpEtag: etag, writeHttpMetadata() {} };
      if (onlyIf?.get("if-none-match") == etag) return object;
      const [, from, to] = /bytes=(\d*)-(\d*)/.exec(range?.get("range") ?? "bytes=0-");
      // As R2 does: a range is there whether or not one was asked for.
      const got = from == "" ? { suffix: +to } : { offset: +from, length: (to == "" ? file.length : +to + 1) - from };
      const start = got.offset ?? file.length - got.suffix;
      return { ...object, range: got, body: new Response(file.slice(start, start + (got.length ?? got.suffix))).body };
    },
  },
};
const ask = async (headers = {}, method = "GET", path = "locket.exe") => {
  const r = await worker.fetch(new Request(`https://gspil.dev/locket/${path}`, { headers, method }), env);
  return [r.status, await r.text(), r.headers.get("content-range"), r.headers.get("content-length")];
};

assert.deepEqual(await ask(), [200, file, null, "12"], "the whole file is a 200");
assert.deepEqual(await ask({ range: "bytes=4-" }), [206, file.slice(4), "bytes 4-11/12", "8"]);
assert.deepEqual(await ask({ range: "bytes=0-1" }), [206, "MZ", "bytes 0-1/12", "2"]);
assert.deepEqual(await ask({ range: "bytes=-3" }), [206, "789", "bytes 9-11/12", "3"]);
assert.deepEqual(await ask({ range: "bytes=4-", "if-range": etag }), [206, file.slice(4), "bytes 4-11/12", "8"], "goes on where it stopped");
assert.deepEqual(await ask({ range: "bytes=4-", "if-range": '"old"' }), [200, file, null, "12"], "a new release starts over");
assert.equal((await ask({ "if-none-match": etag }))[0], 304);
assert.deepEqual((await ask({}, "HEAD")).slice(0, 2), [200, ""]);
assert.equal((await ask({}, "POST"))[0], 405);
assert.equal((await ask({}, "GET", "privacy"))[1], "page");
assert.match((await worker.fetch(new Request("https://gspil.dev/locket/locket.exe"), env)).headers.get("content-disposition"), /filename="locket\.exe"/, "saved under its own name");
list = `${"cd".repeat(32)}  locket.exe\n`;
assert.equal((await ask())[0], 404, "never the program of another release");
list = null;
assert.deepEqual((await ask()).slice(0, 2), [404, "Not out yet"]);
// A click in a browser only reaches download.js when wrangler.toml says so. curl gets there either way.
const first = /^run_worker_first = (\[.*\])/m.exec(fs.readFileSync(new URL("./wrangler.toml", import.meta.url), "utf8"));
assert.ok(first && JSON.parse(first[1]).includes("/locket/locket.exe"), "a browser's click must reach download.js");
console.log("download ok");
