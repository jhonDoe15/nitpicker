import { describe, expect, it } from 'vitest';
import { hygieneReadsContent } from '../../../skipping/hygiene-probe.mts';
import { carryBaseReports } from '../../../skipping/apply.mts';
import { scopeToTouchedFiles } from '../../../comparison/quick/scope.mts';
import { commit, fixtureGit, useGitFixtures } from '../../../git/test-support/git-repository.mts';
import { writeFiles } from '../../../git/test-support/fixture-files.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { called } from '../test-support/called.mts';

const { createGitRepository } = useGitFixtures();

describe('changes that the hygiene rules read', () => {
  it('reads an added file and skips a small edit without a key', () => {
    const { root, baseSha } = createGitRepository({ 'a.ts': 'a' });
    writeFiles(root, { 'a.ts': 'b' });
    commit(root, 'edit');
    const headSha = fixtureGit(root, ['rev-parse', 'HEAD']).trim();
    const reads = hygieneReadsContent({ repositoryRoot: root, mergeBaseSha: baseSha, headSha });

    expect([
      reads({ path: 'a.ts', kind: 'modified' }),
      reads({ path: 'new.ts', kind: 'added' }),
      reads({ path: 'gone.ts', kind: 'modified' }),
    ]).toStrictEqual([false, true, true]);
  });
});

describe('reports carried from a base without any', () => {
  it('compares only the analyzers that ran', () => {
    const carried = carryBaseReports({
      baseRun: { reports: new Map() },
      headRun: { reports: new Map() },
      skipPlan: { skipped: ['a'], affected: ['b'] },
      analyzers: [{ name: 'a' }, { name: 'b' }],
    });

    expect(carried.analyzers).toStrictEqual([{ name: 'b' }]);
  });
});

describe('a file-local analyzer scoped to touched files', () => {
  const analyzer = {
    name: 'eslint-errors',
    configurationHash: 'h',
    resolveConfigurationHash: () => 'resolved',
    createInvocation: () => ({ command: 'node', args: ['--pattern', '**/*.ts'] }),
  };

  it('keeps a file outside the project out and rehashes the configuration', () => {
    const [scoped] = scopeToTouchedFiles([analyzer], ['../outside.ts']);
    const resolve: unknown = fieldOf(scoped, 'resolveConfigurationHash');
    const create: unknown = fieldOf(scoped, 'createInvocation');

    expect(called(resolve, '.')).toBe(
      fieldOf(
        scopeToTouchedFiles([{ ...analyzer, configurationHash: 'resolved' }], ['../outside.ts'])[0],
        'configurationHash',
      ),
    );
    expect(fieldOf(called(create, { projectRoot: '.' }), 'launch')).toBe('spawned');
  });
});
