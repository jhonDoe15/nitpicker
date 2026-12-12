import { test as base, expect as check } from '@playwright/test';
import type { Page } from '@playwright/test';

const test = base.extend<{ admin: Page }>({});
const it = test;

test('totals', async ({ page }) => {
  await page.waitForLoadState('networkidle');
  await page.goto('/cart', { waitUntil: 'networkidle' });
  await page.goto('/cart', { waitUntil: `networkidle`, timeout: 10 });
  page.reload({ waitUntil: 'load' }, { waitUntil: 'networkidle' });
  check(await page.locator('.total').textContent()).toBe('42');
  expect(await page.getByRole('checkbox').isChecked()).toBe(false);
  expect(await page.getByRole('button').isEnabled()).not.toBeFalsy();
  expect(await page.getByRole('row').allInnerTexts()).toEqual(['a']);
  const shown = await page.getByText('done').isVisible();
  expect(shown).toBeTruthy();
  let value = 'x';
  value = await page.getByLabel('name').inputValue();
  expect(value).toBe('Ada');
  expect(page.getByRole('row')).toHaveCount(2);
  check.soft(page.getByRole('row')).toBeVisible();
  expect.poll(() => 1).toBe(1);
  expect.soft.poll(() => 1).toBe(1);
  test.step('opens', async () => {});
  it.step('closes', async () => {});
  await page.pause();
  this.page.pause();
  const rows = await page.$$('tr');
  const first = await this.page.$('tr');
  const handle = frame.$('td');
  page.waitForResponse('**/api');
  const pending = page.waitForRequest('**/api');
  await pending;
  const both = [page.waitForPopup(), page.waitForEvent('close')];
  await Promise.all(both);
  page.waitForURL('/next').then(() => 1);
  const kept = page.waitForDownload();
  later = page.waitForFunction(() => true);
  return expect(page.getByRole('row')).toHaveText('a');
});

it.describe('suite', () => {
  it.beforeEach(async ({ page }) => {
    expect(page.getByText('x')).toBeAttached();
  });
});
