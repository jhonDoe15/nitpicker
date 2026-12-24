import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, expect, it, vi } from 'vitest';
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

function warningsOf(act: () => unknown): readonly unknown[] {
  const warnings: unknown[] = [];
  const emit = vi.spyOn(process, 'emitWarning').mockImplementation((warning) => {
    warnings.push(warning);
  });
  try {
    return [act(), ...warnings];
  } finally {
    emit.mockRestore();
  }
}

it('says why a tarball could not be unpacked', () => {
  const root = mkdtempSync(path.join(cache, 'tar-'));
  const npm = fakeNpm('npm-tar', 'echo not-a-tarball > "$4/p.tgz" && echo p.tgz');
  const [file, warning] = warningsOf(() =>
    fetchedBuild(build, { NITPICKER_NATIVE_CACHE: root, NITPICKER_NPM: npm }),
  );
  expect([file, /\(tar: \S/u.test(String(warning))]).toEqual([undefined, true]);
});

it('says why npm could not be started', () => {
  const root = mkdtempSync(path.join(cache, 'missing-'));
  const npm = path.join(root, 'no-npm');
  expect(
    warningsOf(() => fetchedBuild(build, { NITPICKER_NATIVE_CACHE: root, NITPICKER_NPM: npm })),
  ).toEqual([
    undefined,
    `could not download @tsrs/linux-x64-musl@1.0.0 (npm pack: spawnSync ${npm} ENOENT).`,
  ]);
});

it('reports nothing when the folder in place holds no executable', () => {
  const root = mkdtempSync(path.join(cache, 'other-'));
  const target = path.join(root, '@tsrs+linux-x64-musl@1.0.0');
  const npm = fakeNpm('npm-other', `mkdir -p '${target}' && : > '${target}/other' && ${OK_NPM}`);
  const [file, warning] = warningsOf(() =>
    fetchedBuild(build, { NITPICKER_NATIVE_CACHE: root, NITPICKER_NPM: npm }),
  );
  expect([file, /ENOTEMPTY|EEXIST/u.test(String(warning))]).toEqual([undefined, true]);
});

it('uses the build the fallback folder already holds', () => {
  const root = mkdtempSync(path.join(cache, 'held-'));
  writeFileSync(path.join(root, 'file'), '');
  const fallback = path.join(root, 'fallback');
  const folder = path.join(fallback, '@tsrs+linux-x64-musl@1.0.0');
  mkdirSync(folder, { recursive: true, mode: 0o700 });
  chmodSync(fallback, 0o700);
  writeFileSync(path.join(folder, 'tsrs'), '');
  const blocked = path.join(root, 'file', 'cache');
  expect(fetchedBuild(build, { NITPICKER_NATIVE_CACHE: blocked }, fallback)).toBe(
    path.join(folder, 'tsrs'),
  );
});
