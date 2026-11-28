// Corvus service worker: cache-first, one cache per commit.
// The Pages build writes sw.js from this file with __VERSION__ = the commit.
// Plain ES2017 for iOS 12 Safari.
var VERSION = "__VERSION__";
var CACHE = "corvus-" + VERSION;
var CORE = [
  "./",
  "index.html",
  "manifest.json",
  "https://corvus.gent/assets/brand/favicon-42j45ged.png",
  "https://corvus.gent/assets/brand/apple-touch-icon-uxybv2k9.png",
  "https://corvus.gent/assets/site/social-preview-ubld1fwz.png",
  "https://corvus.gent/assets/brand/corvus-logo-ued0b18n.png",
  "https://corvus.gent/assets/site/icon-192-p24luhff.png",
  "https://corvus.gent/assets/site/icon-512-7g4rr12q.png",
  "https://corvus.gent/assets/brand/apple-touch-icon-152x152-a007rhke.png",
  "https://corvus.gent/assets/brand/apple-touch-icon-167x167-yekfra5g.png",
  "https://corvus.gent/assets/brand/apple-touch-icon-180x180-7gwxo52x.png",
  "landing.js",
  "https://corvus.gent/assets/site/console-s38gvma8.png",
  "https://corvus.gent/assets/site/splash-86vifk8b.png",
  "app/",
  "app/index.html",
  "app/app.js",
  "app/tour.js",
  "app/dio.js",
  "app/diogenes.md",
  "app/pkg/corvus_web.js",
  "app/pkg/corvus_web_bg.wasm",
];

self.addEventListener("install", function (event) {
  event.waitUntil(
    caches.open(CACHE)
      .then(function (cache) { return cache.addAll(CORE); })
      .then(function () { return self.skipWaiting(); })
  );
});

self.addEventListener("activate", function (event) {
  event.waitUntil(
    caches.keys()
      .then(function (keys) {
        return Promise.all(keys.filter(function (k) { return k.indexOf("corvus-") === 0 && k !== CACHE; })
          .map(function (k) { return caches.delete(k); }));
      })
      .then(function () { return self.clients.claim(); })
  );
});

self.addEventListener("fetch", function (event) {
  var request = event.request;
  var url = new URL(request.url);
  var hosted = url.origin === "https://corvus.gent" && url.pathname.indexOf("/assets/") === 0;
  if (request.method !== "GET" || (url.origin !== self.location.origin && !hosted)) return;
  event.respondWith(
    caches.open(CACHE).then(function (cache) {
      // ignoreSearch: app/?profile=... is the same page as app/.
      return cache.match(request, { ignoreSearch: true }).then(function (hit) {
        if (hit) return hit;
        return fetch(request).then(function (response) {
          if (response.ok && (response.type === "basic" || (hosted && response.type === "cors"))) cache.put(request, response.clone());
          return response;
        }).catch(function () {
          if (request.mode === "navigate") {
            var app = new URL(request.url).pathname.indexOf("/app") >= 0;
            return cache.match(app ? "app/index.html" : "index.html");
          }
          throw new Error("offline and not cached: " + request.url);
        });
      });
    })
  );
});
