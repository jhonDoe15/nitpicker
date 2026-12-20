import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, expect, it } from 'vitest';
import { fetchedBuild } from './static-build.mts';

const cache = mkdtempSync(path.join(tmpdir(), 'nitpicker-static-build-'));

afterAll(() => {
  rmSync(cache, { recursive: true, force: true });
});

it('returns the build already in the cache without fetching it', () => {
  const folder = path.join(cache, '@tsrs+linux-x64-musl@1.0.0');
  mkdirSync(folder, { recursive: true });
  writeFileSync(path.join(folder, 'tsrs'), '');
  expect(
    fetchedBuild('@tsrs/linux-x64-musl', '1.0.0', 'tsrs', { NITPICKER_NATIVE_CACHE: cache }),
  ).toBe(path.join(folder, 'tsrs'));
});
