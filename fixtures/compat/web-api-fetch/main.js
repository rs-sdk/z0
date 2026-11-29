const bytes = new TextEncoder().encode("z0");
if (bytes.length !== 2) throw new Error("TextEncoder failed");

const url = new URL("https://example.com/path?q=1");
if (url.hostname !== "example.com") throw new Error("URL parsing failed");

const controller = new AbortController();
controller.abort();
if (!controller.signal.aborted) throw new Error("AbortController failed");

console.log("web-api-fetch: ok");
