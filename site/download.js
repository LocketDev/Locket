// The one program players download. It is bigger than a website file may be: Cloudflare stops at 25 MiB
// for a file in ./public, and R2 stops at 5 TB for an object. Everything else on this host is still the
// site's own files, which the assets binding hands out without coming here.
// In R2 a program is named after its checksum, and the site's own checksum file says which one is out. So the
// program, its checksum and version.json change in the same moment, and an update never meets two halves of a release.
const FILES = {
  "/locket/locket.exe": "locket.exe",
};
const SUM = /^[0-9a-f]{64}(?=\s)/;

export default {
  async fetch(request, env) {
    const url = new URL(request.url), name = FILES[url.pathname];
    if (!name) return env.ASSETS.fetch(request);
    if (request.method != "GET" && request.method != "HEAD") return new Response("Only downloads here", { status: 405, headers: { allow: "GET, HEAD" } });
    const none = () => new Response("Not out yet", { status: 404, headers: { "cache-control": "no-store" } });

    const list = await env.ASSETS.fetch(new Request(new URL(`${url.pathname}.sha256`, url)));
    const sum = list.ok && SUM.exec(await list.text())?.[0];
    if (!sum) return none();
    const key = `${sum}.exe`;

    // A stop and go on a slow line asks for a range, and gets only that part.
    let part = request.headers.has("range");
    let object = await env.DOWNLOADS.get(key, { ...(part && { range: request.headers }), onlyIf: request.headers });
    // The first half is of the release before this one: start over, or the two halves make a broken program.
    const since = request.headers.get("if-range");
    if (object && part && since && since != object.httpEtag) {
      part = false;
      await object.body?.cancel();
      object = await env.DOWNLOADS.get(key);
    }
    if (!object) return none();

    const headers = new Headers();
    object.writeHttpMetadata(headers);
    // Whatever R2 says it is, players are saving a Windows program.
    headers.set("content-type", "application/octet-stream");
    headers.set("content-disposition", `attachment; filename="${name}"`);
    headers.set("etag", object.httpEtag);
    headers.set("accept-ranges", "bytes");
    // As short as the rest of the site, so a replaced file reaches players in five minutes.
    headers.set("cache-control", "public, max-age=300");
    headers.set("x-content-type-options", "nosniff");

    // No body at all when nothing changed since last time.
    if (!object.body) return new Response(null, { status: 304, headers });
    const body = request.method == "HEAD" ? null : object.body;

    // R2 names a range even when nobody asked for one, and a whole file sent as a part confuses browsers.
    if (part && object.range) {
      const { suffix } = object.range, start = suffix === undefined ? object.range.offset ?? 0 : object.size - suffix;
      const length = suffix ?? object.range.length ?? object.size - start;
      headers.set("content-range", `bytes ${start}-${start + length - 1}/${object.size}`);
      headers.set("content-length", String(length));
      return new Response(body, { status: 206, headers });
    }
    headers.set("content-length", String(object.size));
    return new Response(body, { status: 200, headers });
  },
};
