import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { enclosingMember } from './enclosing.mts';
import { inspectRepository } from './inspect.mts';
import { memberProjectOf } from './member-root.mts';

const git = useGitFixtures();

function repository(files: Record<string, string>): string {
  return git.createGitRepository(files, { prefix: 'nitpicker-enclosing-' }).root;
}

function planOf(root: string): NonNullable<ReturnType<typeof inspectRepository>['plan']> {
  const { plan } = inspectRepository({ root });
  if (plan === undefined) {
    throw new Error('expected a plan');
  }
  return plan;
}

describe('the monorepo around a folder', () => {
  it('is declared by an Angular project with a root of its own', () => {
    const root = repository({
      'angular.json': '{"projects":{"a":{"root":""},"b":{"root":1},"c":{"root":"apps/c"}}}',
      'package.json': '{}',
      'apps/c/package.json': '{}',
    });

    expect(enclosingMember(path.join(root, 'apps/c'))?.member.path).toBe('apps/c');
  });

  it('has no member for a folder that is no project of it', () => {
    const root = repository({
      'package.json': '{"workspaces":["web"]}',
      'web/package.json': '{}',
      'notes/readme.md': '',
    });

    expect(enclosingMember(path.join(root, 'notes'))).toBeUndefined();
  });
});

describe('the member project of a working directory', () => {
  const files = {
    'nitpicker.config.json': '{"projects":["apps/web","apps"]}',
    'apps/package.json': '{}',
    'apps/web/package.json': '{}',
    'apps/web/src/a.ts': '',
  };

  it('is the deepest project around it', () => {
    const root = repository(files);
    const plan = planOf(root);
    const previous = process.cwd();
    process.chdir(path.join(root, 'apps/web/src'));
    try {
      expect(memberProjectOf(plan, undefined)?.path).toBe('apps/web');
    } finally {
      process.chdir(previous);
    }
    expect(
      [root, path.join(root, 'apps')].map((directory) => memberProjectOf(plan, directory)?.path),
    ).toEqual([undefined, 'apps']);
  });
});

describe('the submodules of a monorepo in a folder of its repository', () => {
  it('are the ones under that folder', () => {
    const root = repository({
      '.gitmodules': '[submodule "a"]\n path = apps/lib\n[submodule "b"]\n path = other\n',
      'apps/nitpicker.config.json': '{"projects":["web"]}',
      'apps/web/package.json': '{}',
    });

    const { plan } = inspectRepository({ root: path.join(root, 'apps') });

    expect(plan?.submodules).toEqual(['lib']);
  });
});
