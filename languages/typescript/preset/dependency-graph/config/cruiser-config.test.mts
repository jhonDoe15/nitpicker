import { afterEach, describe, expect, it, vi } from 'vitest';
import { TYPESCRIPT_CONFIG_ENVIRONMENT } from '../cruise.mts';

async function loadConfig(typescriptConfig: string): Promise<unknown> {
  vi.stubEnv(TYPESCRIPT_CONFIG_ENVIRONMENT, typescriptConfig);
  vi.resetModules();
  return import('../dependency-cruiser.config.mts');
}

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('the dependency-cruiser config', () => {
  it.each([
    ['', `${TYPESCRIPT_CONFIG_ENVIRONMENT} is required`],
    [
      '/nowhere/tsconfig.json',
      'Dependency-graph TypeScript config is missing: /nowhere/tsconfig.json',
    ],
  ])('refuses the TypeScript config %j', async (typescriptConfig, message) => {
    await expect(loadConfig(typescriptConfig)).rejects.toThrow(new Error(message));
  });
});
