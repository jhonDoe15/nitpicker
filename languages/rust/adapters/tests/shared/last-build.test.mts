import { readdirSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import {
  temporaryRootMaker,
  writeFiles,
} from '../../../../../core/test-support/temporary-roots.mts';
import { forgetLastBuild } from './last-build.mts';

const temporaryRoot = temporaryRootMaker('rust-last-build-');

function workspaceOf(...names: string[]) {
  const packages = names.map((name) => ({ name, manifestPath: '', edition: '2021', targets: [] }));
  return { workspaceRoot: '/work', packages };
}

function builtBy(...names: string[]): string {
  const folder = temporaryRoot();
  forgetLastBuild(folder, workspaceOf(...names));
  writeFiles(folder, { 'llvm-cov-target/tmp/out': '', 'llvm-cov-target/debug/shop': '' });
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

    forgetLastBuild(folder, workspaceOf('shop', 'cart'));

    expect(left(folder)).toEqual(['llvm-cov-target/debug/shop']);
  });

  it('removes the whole build when a package of it is gone from the workspace', () => {
    const folder = builtBy('shop', 'cart');

    forgetLastBuild(folder, workspaceOf('shop', 'basket'));

    expect(left(folder)).toEqual([]);
  });
});
