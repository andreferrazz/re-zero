import { test, expect, addTask, signUp } from './fixtures';

// The server checks one password at a time and answers "too many attempts"
// to a second login that arrives meanwhile. This is the only file that logs
// in, and it does so one test at a time.
test.describe.configure({ mode: 'serial' });

test('a visit without a session goes to the login page', async ({ page }) => {
	await page.goto('/');

	await expect(page).toHaveURL('/login');
	await expect(page.locator('#username')).toBeVisible();
});

test('signing out ends the session', async ({ page, user }) => {
	await page.locator('.user-menu summary').click();
	await page.getByRole('button', { name: 'Sign out' }).click();
	await expect(page).toHaveURL('/login');

	await page.goto('/');
	await expect(page).toHaveURL('/login');
});

test('signing in again shows the same tasks', async ({ page, user }) => {
	await addTask(page, 'Still here after login');
	await page.locator('.user-menu summary').click();
	await page.getByRole('button', { name: 'Sign out' }).click();

	await page.locator('#username').fill(user.username);
	await page.locator('#password').fill(user.password);
	await page.getByRole('button', { name: 'Sign in' }).click();

	await expect(page).toHaveURL('/');
	await expect(page.getByText('Still here after login')).toBeVisible();
});

test('a wrong password is refused', async ({ page, user }) => {
	await page.locator('.user-menu summary').click();
	await page.getByRole('button', { name: 'Sign out' }).click();

	await page.locator('#username').fill(user.username);
	await page.locator('#password').fill('not the password');
	await page.getByRole('button', { name: 'Sign in' }).click();

	await expect(page.getByRole('alert')).toHaveText('Invalid credentials');
	await expect(page).toHaveURL('/login');
});

test("one user cannot see another user's tasks", async ({ page, user, browser }) => {
	await addTask(page, 'Private to the first user');

	const other = await browser.newContext();
	const otherPage = await other.newPage();
	await signUp(otherPage);

	await expect(otherPage.getByText('No tasks yet')).toBeVisible();
	await expect(otherPage.getByText('Private to the first user')).toHaveCount(0);
	await other.close();
});

test('a task added in another tab shows up when this tab is looked at again', async ({
	page,
	user,
	context
}) => {
	const secondTab = await context.newPage();
	await secondTab.goto('/');
	await addTask(secondTab, 'Added elsewhere');
	await expect(page.getByText('Added elsewhere')).toHaveCount(0);

	// What the browser reports when a hidden tab becomes visible again.
	await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));

	await expect(page.getByText('Added elsewhere')).toBeVisible();
});
