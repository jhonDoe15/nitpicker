import { expect, test } from 'vitest';

test('search', async ({ page }) => {
  await page.pause();
  await page.waitForLoadState('networkidle');
  const rows = await page.$$('tr');
  expect(await page.locator('.total').textContent()).toBe('42');
});
