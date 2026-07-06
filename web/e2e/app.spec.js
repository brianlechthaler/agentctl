import { test, expect } from '@playwright/test';

test.describe('agentctl UI', () => {
  test('smoke: nav and agents page load', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByRole('heading', { name: 'agentctl' })).toBeVisible();
    for (const tab of ['Agents', 'Providers', 'Tools', 'Chains', 'RAG']) {
      await expect(page.getByRole('button', { name: tab })).toBeVisible();
    }
    await expect(page.getByRole('heading', { name: 'Create Agent' })).toBeVisible();
  });

  test('providers: form and API list', async ({ page }) => {
    await page.goto('/');
    await page.getByRole('button', { name: 'Providers' }).click();
    await expect(page.getByRole('heading', { name: 'Providers / Models' })).toBeVisible();
    await expect(page.getByPlaceholder('Name (e.g. Local vLLM)')).toBeVisible();
    await expect(page.getByText('Failed to fetch')).not.toBeVisible();
    await page.getByRole('button', { name: 'Show quickstart hints' }).click();
    await expect(page.getByText('vLLM Docker')).toBeVisible();
  });

  test('tools: built-in tools listed', async ({ page }) => {
    await page.goto('/');
    await page.getByRole('button', { name: 'Tools' }).click();
    await expect(page.locator('li strong', { hasText: 'calculator' })).toBeVisible({ timeout: 10000 });
    await expect(page.locator('li strong', { hasText: 'datetime' })).toBeVisible();
    await expect(page.locator('li strong', { hasText: 'echo' })).toBeVisible();
  });

  test('chains and RAG pages load', async ({ page }) => {
    await page.goto('/');
    await page.getByRole('button', { name: 'Chains' }).click();
    await expect(page.getByRole('heading', { name: 'Chains' })).toBeVisible();
    await page.getByRole('button', { name: 'RAG' }).click();
    await expect(page.getByRole('heading', { name: 'RAG Collections' })).toBeVisible();
  });
});
