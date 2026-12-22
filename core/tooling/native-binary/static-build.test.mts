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

const OK_NPM =
  'mkdir -p "$4/pkg" && : > "$4/pkg/tsrs" && tar -czf "$4/p.tgz" -C "$4" pkg && echo p.tgz';

it('keeps the build another process put in place first', () => {
  const root = mkdtempSync(path.join(cache, 'race-'));
  const target = path.join(root, '@tsrs+linux-x64-musl@1.0.0');
  const npm = fakeNpm('npm-race', `mkdir -p '${target}' && : > '${target}/tsrs' && ${OK_NPM}`);
  const file = fetchedBuild(build, { NITPICKER_NATIVE_CACHE: root, NITPICKER_NPM: npm });
  expect(file).toBe(path.join(target, 'tsrs'));
});

it('downloads into the fallback folder when the cache cannot be written', () => {
  const root = mkdtempSync(path.join(cache, 'blocked-'));
  writeFileSync(path.join(root, 'file'), '');
  const fallback = path.join(root, 'fallback');
  const npm = fakeNpm('npm-fallback', OK_NPM);
  const file = fetchedBuild(
    build,
    { NITPICKER_NATIVE_CACHE: path.join(root, 'file', 'cache'), NITPICKER_NPM: npm },
    fallback,
  );
  expect(file).toBe(path.join(fallback, '@tsrs+linux-x64-musl@1.0.0', 'tsrs'));
});

it('reports nothing when no folder can be written', () => {
  const root = mkdtempSync(path.join(cache, 'none-'));
  writeFileSync(path.join(root, 'file'), '');
  const blocked = path.join(root, 'file', 'cache');
  expect(fetchedBuild(build, { NITPICKER_NATIVE_CACHE: blocked }, blocked)).toBeUndefined();
});
