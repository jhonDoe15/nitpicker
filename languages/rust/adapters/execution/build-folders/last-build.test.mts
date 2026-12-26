import { chmodSync, readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  temporaryRootMaker,
  writeFiles,
} from '../../../../../core/test-support/temporary-roots.mts';
import { forgetLastBuild } from './last-build.mts';

const BUILD = 'llvm-cov-target';

const temporaryRoot = temporaryRootMaker('rust-last-build-');

function workspaceOf(...names: string[]) {
  const packages = names.map((name) => ({ name, manifestPath: '', edition: '2021', targets: [] }));
  return { workspaceRoot: '/work', packages };
}

function builtBy(...names: string[]): string {
  const folder = temporaryRoot();
  forgetLastBuild(path.join(folder, BUILD), workspaceOf(...names));
  writeFiles(folder, {
    'llvm-cov-target/tmp/locked/out': '',
    'llvm-cov-target/wasm32-wasip1/tmp/out': '',
    'llvm-cov-target/debug/shop': '',
  });
  chmodSync(path.join(folder, 'llvm-cov-target/tmp/locked'), 0o500);
  return folder;
}

function left(folder: string): string[] {
  return readdirSync(folder, { recursive: true, encoding: 'utf8' })
    .filter((file) => /shop|out/u.test(file))
    .toSorted();
}

describe('forgetLastBuild', () => {
  it('removes the files the tests wrote, and keeps the build', () => {
    const folder = builtBy('shop');

    forgetLastBuild(path.join(folder, BUILD), workspaceOf('shop', 'cart'));

    expect(left(folder)).toEqual(['llvm-cov-target/debug/shop']);
  });

  it('removes the whole build when a package of it is gone from the workspace', () => {
    const folder = builtBy('shop', 'cart');

    forgetLastBuild(path.join(folder, BUILD), workspaceOf('shop', 'basket'));

    expect(left(folder)).toEqual([]);
  });

  it.each(['', '[]', '{}', '{"a'])('removes a build whose packages are listed as %j', (list) => {
    const folder = builtBy('shop');
    writeFileSync(path.join(folder, `${BUILD}-members.json`), list);

    forgetLastBuild(path.join(folder, BUILD), workspaceOf('shop'));

    expect(left(folder)).toEqual([]);
  });
});
