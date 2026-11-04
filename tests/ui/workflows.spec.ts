import { test, expect } from '@playwright/test';

test('browser URLs cannot populate clipboard history or fabricate storage', async ({ page }) => {
  for (const route of ['/', '/?demo=1&theme=light', '/?demo=1&window=quickpaste']) {
    await page.goto(route);
    await expect(page.getByRole('listbox', { name: 'Clipboard history' })).toBeVisible();
    await expect(
      page.getByRole('listbox', { name: 'Clipboard history' }).getByRole('option'),
    ).toHaveCount(0);
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
    await expect(page.getByText(/browser preview/i).first()).toBeVisible();
    await expect(page.getByText('Project handoff reply', { exact: true })).toHaveCount(0);
  }
});

test('unavailable native services are not presented as working tools', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Privacy & storage', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Enable encryption', exact: true })).toBeDisabled();
  await page.getByRole('button', { name: 'About & updates', exact: true }).click();
  await expect(
    page.getByRole('button', { name: 'Updates not configured', exact: true }),
  ).toBeDisabled();
  await expect(page.getByText('Version unavailable', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Storage & backups', exact: true }).click();
  await expect(
    page.getByText('Storage information is available in the desktop app.'),
  ).toBeVisible();
  await expect(
    page.getByRole('button', { name: 'Export readable history', exact: true }),
  ).toBeDisabled();
  await expect(
    page.getByRole('button', { name: 'Open uninstall settings', exact: true }),
  ).toBeDisabled();
});

test('quick-paste chrome fits its minimum size without a sample-data fallback', async ({
  page,
}) => {
  await page.setViewportSize({ width: 380, height: 540 });
  await page.goto('/?demo=1&window=quickpaste');
  await expect(page.getByRole('button', { name: 'Open library', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Close quick paste', exact: true })).toBeVisible();
  await expect(
    page.getByRole('listbox', { name: 'Clipboard history' }).getByRole('option'),
  ).toHaveCount(0);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});
