import { test, expect, signUp } from './fixtures';

// Every action is a plain form or link first; the scripts only make it
// smoother. This test goes through the main path with scripts switched off.
test.use({ javaScriptEnabled: false });

test('add, dot, rephrase and complete without JavaScript', async ({ page }) => {
	await signUp(page);

	await page.locator('#add-input').fill('Plain form task');
	await page.getByRole('button', { name: 'Add', exact: true }).click();
	await expect(page.locator('#active-tasks').getByText('Plain form task')).toBeVisible();

	await page.getByRole('link', { name: 'Rephrase' }).click();
	await expect(page).toHaveURL(/\/tasks\/[0-9a-f-]{36}\/edit$/);
	await page.locator('.edit-form input[name="text"]').fill('Renamed with a form');
	await page.getByRole('button', { name: 'Save' }).click();
	await expect(page).toHaveURL('/');
	await expect(page.locator('#active-tasks').getByText('Renamed with a form')).toBeVisible();

	await page.getByTitle('Dot this task').click();
	await expect(page.locator('#dotted-tasks').getByText('Renamed with a form')).toBeVisible();

	await page.getByRole('button', { name: 'Done' }).click();
	await expect(page.getByText('Renamed with a form')).toHaveCount(0);
	await expect(page.getByText('No tasks yet')).toBeVisible();
});
