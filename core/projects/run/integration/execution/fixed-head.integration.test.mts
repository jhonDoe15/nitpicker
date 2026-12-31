import { readFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { fixtureGit } from '../../../../diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../../diff/git/test-support/fixture-files.mts';
import { projectFiles, useMonorepoFixtures } from '../../test-support/monorepo-harness.mts';
import { fieldOf, textOf } from '../../../../../shared/values/readers.mts';
import { tracedGit } from '../../test-support/git-trace.mts';

const { repository, run, temporaryRoot } = useMonorepoFixtures();
const HEAD_WORKTREE = /built-in: git worktree add --detach \S+\/head [0-9a-f]{40}$/u;
const EDITED = 'let two=2\nexport const web = two;\n';
const FIXED = 'const two = 2;\nexport const web = two;\n';

afterEach(() => {
  vi.unstubAllEnvs();
});

function edited(): string {
  const root = repository({
    'nitpicker.config.json': JSON.stringify({ projects: ['web', 'admin'] }),
    ...projectFiles('web', {
      'package.json': '{ "name": "web", "version": "1.0.0" }\n',
      'src/web.mjs': 'export const web = 1;\n',
    }),
    ...projectFiles('admin', {
      'package.json': '{ "name": "admin", "version": "1.0.0" }\n',
      'src/admin.mjs': 'export const admin = 1;\n',
    }),
  });
  writeFiles(root, {
    'web/src/web.mjs': EDITED,
    'admin/src/admin.mjs': 'export const admin = 2;\n',
  });
  return root;
}

describe('the head of a monorepo run that fixes', () => {
  it.each([
    ['comparison', ['--fix'], {}],
    ['--all', ['--all', '--fix', '--rule', 'eslint/prefer-const'], { withoutBase: true } as const],
  ])('holds the files that a project fixed in a %s run', async (_name, command, base) => {
    const root = edited();
    const headWorktrees = tracedGit(temporaryRoot, HEAD_WORKTREE);

    const fixed = await run(root, [...command, '--jobs', '1'], {
      ...base,
      environment: { XDG_CACHE_HOME: temporaryRoot('nitpicker-fixed-head-cache-') },
    });

    const heads = ['web', 'admin'].map((project) =>
      textOf(fieldOf(fixed.json(`${project}/summary.json`), 'headSha')),
    );
    const digests = ['web', 'admin'].map((project) =>
      fieldOf(fixed.json(`${project}/summary.json`), 'workingTree'),
    );
    expect(readFileSync(path.join(root, 'web/src/web.mjs'), 'utf8')).toBe(FIXED);
    expect(fixtureGit(root, ['show', `${String(heads[0])}:web/src/web.mjs`])).toBe(FIXED);
    expect(heads[1]).not.toBe(heads[0]);
    expect(digests[1]).not.toBe(digests[0]);
    expect(headWorktrees()).toHaveLength(2);
  });

  it('holds what a fix did to the files that git tracks', async () => {
    const root = edited();
    writeFiles(root, { 'web/.env': 'SECRET_TOKEN=abc123\n' });
    fixtureGit(root, ['add', '--force', 'web/.env']);

    const fixed = await run(root, [
      '--fix',
      '--rule',
      'repository-hygiene/committed-env-file',
      '--jobs',
      '1',
    ]);

    const headSha = textOf(fieldOf(fixed.json('web/summary.json'), 'headSha'));
    expect(fixed.out).toContain('Fixed files:\n(none)');
    expect(fixtureGit(root, ['ls-files', 'web/.env'])).toBe('');
    expect(fixtureGit(root, ['ls-tree', '--name-only', headSha, 'web/.env'])).toBe('');
  });

  it('is the shared one when a dry run only shows the fixes', async () => {
    const root = edited();

    const shown = await run(root, ['--fix', '--dry-run', '--jobs', '1']);

    const [web, admin] = ['web', 'admin'].map((project) =>
      fieldOf(shown.json(`${project}/summary.json`), 'headSha'),
    );
    expect(web).toBe(admin);
    expect(readFileSync(path.join(root, 'web/src/web.mjs'), 'utf8')).toBe(EDITED);
  });
});
