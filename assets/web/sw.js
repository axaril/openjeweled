// Keeps the last build of the game for offline use.
//
// There is no version to raise. Trunk puts a hash of the contents in the names of the files that
// the page uses, so the page itself says which build it belongs to. The page is always asked for
// from the network first, and a file with a hash never changes, so it can come from the cache.
// Once a new page and all of its files are saved, whatever it does not use is deleted.

// Other projects on the same GitHub Pages domain share the caches, so the name must be our own.
const CACHE = "openjeweled";
const PAGE = self.registration.scope;
// In milliseconds. After this the saved page is used, if there is one.
const PATIENCE = 3000;
const HASHED = /-[0-9a-f]{16}(_bg)?\.\w+$/;

/** The addresses of the files with a hash that a page uses. */
function filesOf(html) {
  const quoted = [...html.matchAll(/["']([^"'\s]+)["']/g)].map((match) => match[1]);
  return new Set(quoted.filter((path) => HASHED.test(path)).map((path) => new URL(path, PAGE).href));
}

async function download(url, options) {
  const response = await fetch(url, options);
  if (!response.ok) throw new Error(`${url}: ${response.status}`);
  return response;
}

/** Save a page and its files. The page goes last, so that a saved one is always complete. */
async function save(page) {
  const files = filesOf(await page.clone().text());
  if (files.size === 0) throw new Error("not a page of the game");
  const cache = await caches.open(CACHE);
  await Promise.all(
    [...files].map(async (url) => {
      if (!(await cache.match(url))) await cache.put(url, await download(url));
    }),
  );
  await cache.put(PAGE, page);
  for (const request of await cache.keys()) {
    if (request.url !== PAGE && !files.has(request.url)) await cache.delete(request);
  }
}

// Asks the server even if the browser has a copy that it thinks is still fresh.
const downloadPage = () => download(PAGE, { cache: "no-cache" });

function openPage(event) {
  const fresh = downloadPage();
  // Goes on in the background, also when the saved page is used in the meantime.
  event.waitUntil(
    fresh
      .then((page) => save(page.clone()))
      .catch((error) => console.warn("Not saved for offline use:", error)),
  );
  const saved = async () => (await caches.open(CACHE)).match(PAGE);
  const late = new Promise((resolve) => setTimeout(resolve, PATIENCE)).then(saved);
  return Promise.race([
    fresh.catch(async (error) => {
      const page = await saved();
      if (page) return page;
      throw error;
    }),
    late.then((page) => page ?? fresh),
  ]);
}

async function openFile(request) {
  const cache = await caches.open(CACHE);
  return (await cache.match(request.url)) ?? fetch(request);
}

self.addEventListener("install", (event) => {
  self.skipWaiting();
  event.waitUntil(downloadPage().then(save));
});

self.addEventListener("activate", (event) => event.waitUntil(self.clients.claim()));

self.addEventListener("fetch", (event) => {
  const { request } = event;
  if (request.method !== "GET" || !request.url.startsWith(PAGE)) return;
  const path = request.url.slice(PAGE.length).split(/[?#]/)[0];
  if (request.mode === "navigate") {
    if (path === "" || path === "index.html") event.respondWith(openPage(event));
  } else if (HASHED.test(path)) {
    event.respondWith(openFile(request));
  }
});
