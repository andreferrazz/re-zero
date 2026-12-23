import { defineConfig } from '@playwright/test';

const PORT = 8091;

export default defineConfig({
	testDir: 'tests/e2e',
	fullyParallel: true,
	forbidOnly: !!process.env.CI,
	reporter: 'list',
	// The Rust server, on its own port and its own database. Needs the
	// Postgres container running and sqlx-cli installed.
	webServer: {
		command: 'cargo sqlx database create && cargo run',
		cwd: 'server',
		url: `http://127.0.0.1:${PORT}/healthz`,
		reuseExistingServer: !process.env.CI,
		timeout: 300_000,
		env: {
			DATABASE_URL: 'postgres://rezero:rezero@localhost:5432/rezero_e2e',
			// Build against the saved query metadata: the test database is
			// empty until the server has started and run its migrations.
			SQLX_OFFLINE: 'true',
			BIND_ADDR: `127.0.0.1:${PORT}`,
			ALLOW_SIGNUP: 'true'
		}
	},
	use: {
		baseURL: `http://127.0.0.1:${PORT}`,
		locale: 'en-US',
		// The service worker has no part in these tests and would only add
		// caching between them.
		serviceWorkers: 'block'
	}
});
