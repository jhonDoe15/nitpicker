import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, expect, it } from 'vitest';
import { fetchedBuild } from './static-build.mts';

const cache = mkdtempSync(path.join(tmpdir(), 'nitpicker-static-build-'));
const build = { name: '@tsrs/linux-x64-musl', version: '1.0.0', executable: 'tsrs' };

afterAll(() => {
  rmSync(cache, { recursive: true, force: true });
});

function fakeNpm(name: string, script: string): string {
  const file = path.join(cache, name);
  writeFileSync(file, `#!/bin/sh\n${script}\n`);
  chmodSync(file, 0o755);
  return file;
}

it('returns the build already in the cache without fetching it', () => {
  const folder = path.join(cache, '@tsrs+linux-x64-musl@1.0.0');
  mkdirSync(folder, { recursive: true });
  writeFileSync(path.join(folder, 'tsrs'), '');
  expect(fetchedBuild(build, { NITPICKER_NATIVE_CACHE: cache })).toBe(path.join(folder, 'tsrs'));
});

it('unpacks the npm tarball into the cache', () => {
  const root = mkdtempSync(path.join(cache, 'ok-'));
  const npm = fakeNpm(
    'npm-ok',
    'mkdir -p "$4/pkg" && : > "$4/pkg/tsrs" && tar -czf "$4/p.tgz" -C "$4" pkg && echo p.tgz',
  );
  const file = fetchedBuild(build, { NITPICKER_NATIVE_CACHE: root, NITPICKER_NPM: npm });
  expect(file).toBe(path.join(root, '@tsrs+linux-x64-musl@1.0.0', 'tsrs'));
});

it('reports nothing when npm cannot pack the build', () => {
  const root = mkdtempSync(path.join(cache, 'fail-'));
  const npm = fakeNpm('npm-fail', 'exit 1');
  expect(fetchedBuild(build, { NITPICKER_NATIVE_CACHE: root, NITPICKER_NPM: npm })).toBeUndefined();
});
