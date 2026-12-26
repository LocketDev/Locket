// The one program players download. It is bigger than a website file may be: Cloudflare stops at 25 MiB
// for a file in ./public, and R2 stops at 5 TB for an object. Everything else on this host is still the
// site's own files, which the assets binding hands out without coming here.
const FILES = {
  "/hexlite/hexlite.exe": "hexlite.exe",
};

export default {
  async fetch(request, env) {
    const key = FILES[new URL(request.url).pathname];
    if (!key) return env.ASSETS.fetch(request);
    if (request.method != "GET" && request.method != "HEAD") return new Response("Only downloads here", { status: 405, headers: { allow: "GET, HEAD" } });

    // A stop and go on a slow line asks for a range, and gets only that part.
    const object = await env.DOWNLOADS.get(key, { range: request.headers, onlyIf: request.headers });
    if (!object) return new Response("Not out yet", { status: 404, headers: { "cache-control": "no-store" } });

    const headers = new Headers();
    object.writeHttpMetadata(headers);
    // Whatever R2 says it is, players are saving a Windows program.
    headers.set("content-type", "application/octet-stream");
    headers.set("content-disposition", `attachment; filename="${key}"`);
    headers.set("etag", object.httpEtag);
    headers.set("accept-ranges", "bytes");
    // As short as the rest of the site, so a replaced file reaches players in five minutes.
    headers.set("cache-control", "public, max-age=300");
    headers.set("x-content-type-options", "nosniff");

    // No body at all when nothing changed since last time (a 304), and nothing to send for a HEAD.
    const body = "body" in object && object.body ? object.body : null;
    if (!body) return new Response(null, { status: !("body" in object) ? 304 : 200, headers });

    const range = object.range;
    if (range && range.offset !== undefined) {
      const start = range.offset, length = range.length ?? object.size - start;
      headers.set("content-range", `bytes ${start}-${start + length - 1}/${object.size}`);
      headers.set("content-length", String(length));
      return new Response(request.method == "HEAD" ? null : body, { status: 206, headers });
    }
    headers.set("content-length", String(object.size));
    return new Response(request.method == "HEAD" ? null : body, { status: 200, headers });
  },
};
