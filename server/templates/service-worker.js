// Re-zero's service worker. It makes the app installable and gives it a
// friendly page when there is no connection. It never stores pages or task
// data: those always come from the server.
//
// This file is rendered by the server, which fills in the asset version.
// A new version means a new file, which is how browsers learn to update.

const VERSION = '{{ version }}';
const CACHE = `rezero-${VERSION}`;
const OFFLINE_URL = '/offline';

const PRECACHE = [
	OFFLINE_URL,
	`/app.css?v=${VERSION}`,
	`/app.js?v=${VERSION}`,
	`/htmx.min.js?v=${VERSION}`,
	'/favicon.svg',
	'/icons/icon-192.png'
];

self.addEventListener('install', (event) => {
	event.waitUntil(
		caches
			.open(CACHE)
			.then((cache) => cache.addAll(PRECACHE))
			.then(() => self.skipWaiting())
	);
});

// Drop every cache that is not the current one. That covers older versions
// of this worker and whatever the previous SvelteKit app left behind.
self.addEventListener('activate', (event) => {
	event.waitUntil(
		(async () => {
			for (const key of await caches.keys()) {
				if (key !== CACHE) await caches.delete(key);
			}
			await self.clients.claim();
		})()
	);
});

// Files whose content never changes under the same URL.
function isStaticFile(url) {
	return (
		url.searchParams.has('v') ||
		url.pathname.startsWith('/icons/') ||
		url.pathname === '/favicon.svg' ||
		url.pathname === '/favicon.ico'
	);
}

async function fromCacheOrNetwork(request) {
	const cached = await caches.match(request);
	if (cached) return cached;

	const response = await fetch(request);
	if (response.ok) {
		const cache = await caches.open(CACHE);
		cache.put(request, response.clone());
	}
	return response;
}

self.addEventListener('fetch', (event) => {
	const { request } = event;
	const url = new URL(request.url);

	if (request.method !== 'GET' || url.origin !== self.location.origin) return;

	// A page load: always from the network, with the offline page as fallback.
	if (request.mode === 'navigate') {
		event.respondWith(fetch(request).catch(() => caches.match(OFFLINE_URL)));

		// Store the offline page again while there is a connection, so that it
		// follows a change of language or theme.
		event.waitUntil(
			caches
				.open(CACHE)
				.then((cache) => cache.add(OFFLINE_URL))
				.catch(() => {})
		);
		return;
	}

	if (isStaticFile(url)) {
		event.respondWith(fromCacheOrNetwork(request));
	}

	// Everything else, such as the lists fetched by htmx, is left alone.
});
