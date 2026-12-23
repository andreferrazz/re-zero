import { test, expect, addTask } from './fixtures';

const editField = '.edit-form input[name="text"]';

test('rephrase a task with Enter', async ({ page, user }) => {
	await addTask(page, 'Hard task');

	await page.getByRole('link', { name: 'Rephrase' }).click();
	const field = page.locator(editField);
	await expect(field).toHaveValue('Hard task');
	await expect(field).toBeFocused();
	await field.fill('Do 5 minutes on hard task');
	await field.press('Enter');

	await expect(page.locator('#active-tasks .task-text')).toHaveText(['Do 5 minutes on hard task']);
});

test('leaving the field saves the new text', async ({ page, user }) => {
	await addTask(page, 'Vague task');

	await page.getByRole('link', { name: 'Rephrase' }).click();
	await page.locator(editField).fill('Clear task');
	await page.getByRole('heading', { name: 'Re-zero' }).click();

	await expect(page.locator('#active-tasks .task-text')).toHaveText(['Clear task']);
});

test('Escape cancels without saving', async ({ page, user }) => {
	await addTask(page, 'Keep this text');

	await page.getByRole('link', { name: 'Rephrase' }).click();
	const field = page.locator(editField);
	await field.fill('Changed text');
	await field.press('Escape');

	await expect(page.locator(editField)).toHaveCount(0);
	await expect(page.locator('#active-tasks .task-text')).toHaveText(['Keep this text']);
});

test('the Cancel link discards what was typed', async ({ page, user }) => {
	await addTask(page, 'Keep this too');

	await page.getByRole('link', { name: 'Rephrase' }).click();
	await page.locator(editField).fill('Never saved');
	await page.getByRole('link', { name: 'Cancel' }).click();

	await expect(page.locator(editField)).toHaveCount(0);
	await expect(page.locator('#active-tasks .task-text')).toHaveText(['Keep this too']);
});

test('saving empty text keeps the task as it was', async ({ page, user }) => {
	await addTask(page, 'Not empty');

	await page.getByRole('link', { name: 'Rephrase' }).click();
	const field = page.locator(editField);
	await field.fill('   ');
	await field.press('Enter');

	await expect(page.locator(editField)).toHaveCount(0);
	await expect(page.locator('#active-tasks .task-text')).toHaveText(['Not empty']);
});
