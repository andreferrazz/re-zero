import { test, expect, addTask, taskRow } from './fixtures';

test('added tasks appear with the newest first', async ({ page, user }) => {
	await addTask(page, 'Task A');
	await addTask(page, 'Task B');
	await addTask(page, 'Task C');

	await expect(page.locator('#active-tasks .task-text')).toHaveText(['Task C', 'Task B', 'Task A']);
});

test('adding a task clears the field and keeps the cursor in it', async ({ page, user }) => {
	await page.locator('#add-input').fill('First');
	await page.locator('#add-input').press('Enter');

	await expect(page.locator('#active-tasks').getByText('First')).toBeVisible();
	await expect(page.locator('#add-input')).toHaveValue('');
	await expect(page.locator('#add-input')).toBeFocused();
});

test('dotting a task moves it to the dotted section', async ({ page, user }) => {
	await addTask(page, 'Easy task');

	await page.getByTitle('Dot this task').click();

	await expect(page.getByRole('heading', { name: 'Dotted tasks' })).toBeVisible();
	await expect(page.locator('#dotted-tasks').getByText('Easy task')).toBeVisible();
	await expect(page.getByText('No tasks yet')).toBeVisible();
});

test('undotting a task returns it to the active list', async ({ page, user }) => {
	await addTask(page, 'Changed my mind');
	await page.getByTitle('Dot this task').click();

	await page.getByTitle('Undot this task').click();

	await expect(page.locator('#active-tasks').getByText('Changed my mind')).toBeVisible();
	await expect(page.locator('#dotted-tasks')).toHaveCount(0);
});

test('completing a dotted task removes it', async ({ page, user }) => {
	await addTask(page, 'Complete me');
	await page.getByTitle('Dot this task').click();

	await page.getByRole('button', { name: 'Done' }).click();

	await expect(page.getByText('Complete me')).toHaveCount(0);
	await expect(page.getByText('No tasks yet')).toBeVisible();
});

test('deleting an active task removes it', async ({ page, user }) => {
	await addTask(page, 'Keep me');
	await addTask(page, 'Delete me');

	await taskRow(page, 'Delete me').getByRole('button', { name: 'Delete' }).click();

	await expect(page.getByText('Delete me')).toHaveCount(0);
	await expect(page.getByText('Keep me')).toBeVisible();
});

test('re-entering a dotted task replaces it with a new active one', async ({ page, user }) => {
	await addTask(page, 'First task');
	await addTask(page, 'Re-enter me');
	await taskRow(page, 'Re-enter me').getByTitle('Dot this task').click();

	await page.getByRole('link', { name: 'Re-enter' }).click();
	const field = page.locator('.edit-form input[name="text"]');
	await expect(field).toHaveValue('Re-enter me');
	await field.fill('Re-entered version');
	await field.press('Enter');

	await expect(page.locator('#active-tasks .task-text')).toHaveText([
		'Re-entered version',
		'First task'
	]);
	await expect(page.getByText('Re-enter me')).toHaveCount(0);
	await expect(page.locator('#dotted-tasks')).toHaveCount(0);
});

test('undot all returns every dotted task to the active list', async ({ page, user }) => {
	await addTask(page, 'Task A');
	await addTask(page, 'Task B');
	await taskRow(page, 'Task A').getByTitle('Dot this task').click();
	await expect(page.locator('#dotted-tasks .task-row')).toHaveCount(1);
	await taskRow(page, 'Task B').getByTitle('Dot this task').click();
	await expect(page.locator('#dotted-tasks .task-row')).toHaveCount(2);

	await page.getByRole('button', { name: 'Undot all' }).click();

	await expect(page.locator('#active-tasks .task-row')).toHaveCount(2);
	await expect(page.getByRole('heading', { name: 'Dotted tasks' })).toHaveCount(0);
});

test('a link written in a task can be clicked', async ({ page, user }) => {
	await page.locator('#add-input').fill('read [the docs](https://example.com/guide)');
	await page.getByRole('button', { name: 'Add', exact: true }).click();

	const link = page.locator('#active-tasks').getByRole('link', { name: 'the docs' });
	await expect(link).toHaveAttribute('href', 'https://example.com/guide');
	await expect(link).toHaveAttribute('target', '_blank');
});

test('actions do not reload the page', async ({ page, user }) => {
	await page.evaluate(() => ((window as any).stillHere = true));

	await addTask(page, 'No reload');
	await page.getByTitle('Dot this task').click();
	await page.getByRole('button', { name: 'Done' }).click();
	await expect(page.getByText('No tasks yet')).toBeVisible();

	expect(await page.evaluate(() => (window as any).stillHere)).toBe(true);
});
