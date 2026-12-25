import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  nestedCheckout,
  useGitCheckouts,
} from '../../../../../core/diff/git/test-support/git-checkout.mts';
import { resolveLayoutFor } from '../../layout.mts';
import { loadPackages } from './packages.mts';

const { gitCheckout } = useGitCheckouts();
const layout = resolveLayoutFor({});
let directory: string;

function write(files: Readonly<Record<string, string>>) {
  directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-packages-'));
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(directory, name)), { recursive: true });
    writeFileSync(path.join(directory, name), text);
  }
  return directory;
}

function names(project: string) {
  return loadPackages(project, layout)
    .packages.map(({ name }) => name)
    .toSorted();
}

afterEach(() => {
  rmSync(directory, { recursive: true, force: true });
});

describe('workspace discovery', () => {
  it('reads npm workspaces in the object form, skipping manifests without a name', () => {
    const project = write({
      'package.json': '{"name":"root","workspaces":{"packages":["libs/**"]}}',
      'libs/a/package.json': '{"name":"a"}',
      'libs/group/b/package.json': '{"name":"b","private":true}',
      'libs/marker/package.json': '{"type":"module"}',
      'libs/node_modules/c/package.json': '{"name":"c"}',
    });

    expect(names(project)).toEqual(['a', 'b', 'root']);
  });

  it('reads pnpm workspaces and honours negated patterns', () => {
    const project = write({
      'package.json': '{"name":"root","private":true}',
      'pnpm-workspace.yaml': "packages:\n    - 'apps/*'\n    - '!apps/skip'\n",
      'apps/one/package.json': '{"name":"one"}',
      'apps/skip/package.json': '{"name":"skip"}',
    });

    expect(names(path.join(project, 'apps/one'))).toEqual(['one', 'root']);
  });

  it('does not look for a workspace above the repository root', () => {
    const project = write({
      'package.json': '{"name":"outer","workspaces":["repo/packages/*"]}',
      'repo/.git/HEAD': 'ref: refs/heads/main\n',
      'repo/packages/app/package.json': '{"name":"app","private":true}',
    });

    expect(names(path.join(project, 'repo/packages/app'))).toEqual(['app']);
  });

  it('takes the members of the Git checkout, not ignored folders or nested checkouts', () => {
    const project = gitCheckout(
      {
        'package.json': '{"name":"root","private":true,"workspaces":["packages/*"]}',
        'packages/a/package.json': '{"name":"a"}',
        'packages/scratch/package.json': '{"name":"scratch"}',
        ...nestedCheckout('packages/agent', { 'package.json': '{"name":"agent"}' }),
      },
      ['packages/scratch/'],
    );

    expect(names(project)).toEqual(['a', 'root']);
  });

  it('calls a package published only when it is public and says what it ships', () => {
    const project = write({
      'package.json': '{"name":"root","private":true,"workspaces":["pkg/*"]}',
      'pkg/lib/package.json': '{"name":"lib","exports":"./src/index.ts"}',
      'pkg/bare/package.json': '{"name":"bare","version":"1.0.0"}',
      'pkg/hidden/package.json': '{"name":"hidden","private":true,"main":"index.js"}',
    });
    const info = loadPackages(path.join(project, 'pkg/lib'), layout);
    const { packages } = info;

    expect(
      packages.map(({ name, published }) => `${name} ${String(published)}`).toSorted(),
    ).toEqual(['bare false', 'hidden false', 'lib true', 'root false']);
    expect(info.packageOf(path.join(project, 'pkg/lib/src/a.ts'))?.name).toBe('lib');
    expect(info.packageOf(path.join(project, 'other/a.ts'))?.name).toBe('root');
  });
});

describe('the excluded globs of workspace discovery', () => {
  it('compiles a glob only for a directory that has its plain text', () => {
    const project = write({
      'package.json': '{"name":"root","workspaces":["libs/**"]}',
      'libs/a/package.json': '{"name":"a"}',
      'libs/vendor/b/package.json': '{"name":"b"}',
    });
    const compiled = vi.spyOn(path.posix, 'matchesGlob');

    const found = loadPackages(project, { excludedGlobs: ['**/vendor/**'] }).packages;

    expect(found.map(({ name }) => name).toSorted()).toEqual(['a', 'root']);
    const asked = compiled.mock.calls.filter(([, glob]) => glob === '**/vendor/**');
    expect([...new Set(asked.map(([value]) => value))]).toEqual(['libs/vendor/x']);
    compiled.mockRestore();
  });
});
