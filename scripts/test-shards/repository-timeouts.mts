import path from 'node:path';
import { expect, vi } from 'vitest';
import { readConfigFile } from '../../core/configuration/config.mts';
import { applyVitestTimeouts } from '../../languages/typescript/adapters/test-runners/vitest/test-timeouts-setup.mts';

const root = path.resolve(import.meta.dirname, '../..');
applyVitestTimeouts(
  readConfigFile(root),
  { file: String(expect.getState().testPath), root },
  (settings: Parameters<typeof vi.setConfig>[0]) => {
    vi.setConfig(settings);
  },
);
