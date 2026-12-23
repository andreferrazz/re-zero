import { test as base, expect, type Page } from '@playwright/test';
import { randomUUID } from 'node:crypto';

const PASSWORD = 'correct horse battery staple';

export type User = { username: string; password: string };

/** A username no other test has used, so tests never see each other's tasks. */
export function uniqueUsername(): string {
	return `user-${randomUUID()}`;
}

/** Creates an account through the signup page and lands on the task page. */
export async function signUp(page: Page, username = uniqueUsername()): Promise<User> {
	await page.goto('/signup');
	await page.locator('#username').fill(username);
	await page.locator('#password').fill(PASSWORD);
	await page.locator('#confirm-password').fill(PASSWORD);
	await page.getByRole('button', { name: 'Create account' }).click();
	await expect(page.locator('#add-input')).toBeVisible();
	return { username, password: PASSWORD };
}

/** Adds a task and waits until it is in the active list. */
export async function addTask(page: Page, text: string): Promise<void> {
	await page.locator('#add-input').fill(text);
	await page.getByRole('button', { name: 'Add', exact: true }).click();
	await expect(page.locator('#active-tasks').getByText(text, { exact: true })).toBeVisible();
}

/** The row of the task with this text, in either list. */
export function taskRow(page: Page, text: string) {
	return page.locator('.task-row').filter({ hasText: text });
}

/**
 * `user` is a fresh account that is already signed in when the test starts.
 * Naming it in a test's arguments is enough to get it. This replaces the
 * IndexedDB wipe of the old tests: nothing is reset, each test simply has
 * its own account.
 */
export const test = base.extend<{ user: User }>({
	user: async ({ page }, use) => {
		await use(await signUp(page));
	}
});

export { expect };
