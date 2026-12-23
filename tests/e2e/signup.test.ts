import { test, expect, signUp, uniqueUsername } from './fixtures';

test('the signup page shows its fields', async ({ page }) => {
	await page.goto('/signup');

	await expect(page.getByText('Create an account to start your list')).toBeVisible();
	await expect(page.locator('#username')).toBeVisible();
	await expect(page.locator('#password')).toBeVisible();
	await expect(page.locator('#confirm-password')).toBeVisible();
	await expect(page.getByRole('button', { name: 'Create account' })).toBeVisible();
});

test('navigate from login to signup', async ({ page }) => {
	await page.goto('/login');

	await page.getByRole('link', { name: 'Create an account' }).click();

	await expect(page.locator('#confirm-password')).toBeVisible();
	await expect(page.getByText('Create an account to start your list')).toBeVisible();
});

test('navigate from signup to login', async ({ page }) => {
	await page.goto('/signup');

	await page.getByRole('link', { name: 'Already have an account? Sign in' }).click();

	await expect(page).toHaveURL('/login');
	await expect(page.getByText('Sign in to see your tasks')).toBeVisible();
});

test('show an error when the passwords do not match', async ({ page }) => {
	await page.goto('/signup');
	const username = uniqueUsername();

	await page.locator('#username').fill(username);
	await page.locator('#password').fill('password123');
	await page.locator('#confirm-password').fill('different');
	await page.getByRole('button', { name: 'Create account' }).click();

	await expect(page.getByRole('alert')).toHaveText('Passwords do not match');
	await expect(page.locator('#username')).toHaveValue(username);
});

test('show an error when the username is taken', async ({ page, browser }) => {
	const { username } = await signUp(page);

	// A second visitor, with no session, tries the same name.
	const other = await browser.newContext();
	const otherPage = await other.newPage();
	await otherPage.goto('/signup');
	await otherPage.locator('#username').fill(username);
	await otherPage.locator('#password').fill('password123');
	await otherPage.locator('#confirm-password').fill('password123');
	await otherPage.getByRole('button', { name: 'Create account' }).click();

	await expect(otherPage.getByRole('alert')).toHaveText('Username already taken');
	await other.close();
});

test('a successful signup lands on the task page, signed in', async ({ page }) => {
	const { username } = await signUp(page);

	await expect(page).toHaveURL('/');
	await expect(page.locator('.user-menu')).toContainText(username);
	await expect(page.getByText('No tasks yet')).toBeVisible();
});
