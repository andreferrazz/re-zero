import { test, expect } from './fixtures';

test('go to the how-it-works page and back', async ({ page, user }) => {
	await page.getByRole('link', { name: 'How it works' }).click();

	await expect(page).toHaveURL('/how-it-works');
	await expect(page.getByRole('heading', { name: 'What is Resistance Zero?' })).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Core Principles' })).toBeVisible();

	await page.getByRole('link', { name: 'Back to tasks' }).click();

	await expect(page).toHaveURL('/');
	await expect(page.locator('#add-input')).toBeVisible();
});

test('the how-it-works page needs no account', async ({ page }) => {
	await page.goto('/how-it-works');

	await expect(page.getByRole('heading', { name: 'How Re-zero works' })).toBeVisible();
});

test('the login page shows its fields', async ({ page }) => {
	await page.goto('/login');

	await expect(page.getByText('Sign in to see your tasks')).toBeVisible();
	await expect(page.locator('#username')).toBeVisible();
	await expect(page.locator('#password')).toBeVisible();
	await expect(page.getByRole('button', { name: 'Sign in' })).toBeVisible();
});

test('Shift+L focuses the add field and Escape leaves it', async ({ page, user }) => {
	await page.locator('#add-input').blur();

	await page.keyboard.press('Shift+L');
	await expect(page.locator('#add-input')).toBeFocused();

	await page.keyboard.press('Escape');
	await expect(page.locator('#add-input')).not.toBeFocused();
});

test('the theme choice survives a reload', async ({ page, user }) => {
	await page.emulateMedia({ colorScheme: 'light' });
	const html = page.locator('html');
	await expect(html).not.toHaveAttribute('data-theme', /.+/);

	await page.getByRole('button', { name: 'Switch between light and dark' }).click();
	await expect(html).toHaveAttribute('data-theme', 'dark');

	await page.reload();
	await expect(html).toHaveAttribute('data-theme', 'dark');
});

test('the language choice survives a reload', async ({ page, user }) => {
	await expect(page.locator('html')).toHaveAttribute('lang', 'en');

	await page.locator('.locale-toggle').click();
	await expect(page.locator('html')).toHaveAttribute('lang', 'pt-BR');
	await expect(page.locator('#add-input')).toHaveAttribute(
		'placeholder',
		'Adicionar uma nova tarefa...'
	);

	await page.reload();
	await expect(page.locator('html')).toHaveAttribute('lang', 'pt-BR');
	await expect(page.getByRole('button', { name: 'Adicionar', exact: true })).toBeVisible();
});
