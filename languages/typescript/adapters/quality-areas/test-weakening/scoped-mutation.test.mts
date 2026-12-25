import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  fixtureGit,
  useGitFixtures,
} from '../../../../../core/diff/git/test-support/git-repository.mts';
import { TESTS_FAILED_SKIPPED_RULE } from '../../../../../shared/rules/finding-parts.mts';
import { defaultResolvedLayout as layout } from '../../../preset/layout.mts';
import { testOptions } from '../../test-runners/test-support/test-options.mts';
import type { QualityAreaOptions } from '../typed/area-types.mts';
import type { Mutant, MutationOutcome } from '../typed/mutation.mts';
import { runScopedMutation } from './scoped-mutation.mts';
import { testedSourceModules } from './tested-modules.mts';

const { createGitRepository } = useGitFixtures();

const SURVIVED: Mutant = {
  status: 'Survived',
  mutatorName: 'ConditionalExpression',
  location: { start: { line: 1, column: 1 } },
};
const HEAD = { report: { files: { 'src/m0.ts': { mutants: [SURVIVED] } } } };
const FINDING = {
  tool: 'mutation',
  path: '.',
  message: 'stopped',
  classification: 'descriptive',
} as const;

function changedTests(moduleCount: number): QualityAreaOptions {
  const modules = Array.from({ length: moduleCount }, (_, index) => `src/m${String(index)}.ts`);
  const imports = modules.map((modulePath) => `import '../${modulePath}';`).join('\n');
  const { root } = createGitRepository({
    ...Object.fromEntries(modules.map((modulePath) => [modulePath, 'export {};\n'])),
    'test/a.test.ts': '',
  });
  const baselineRoot = path.join(root, '.base-worktree');
  fixtureGit(root, ['worktree', 'add', '-q', '--detach', '.base-worktree', 'HEAD']);
  writeFileSync(path.join(root, 'test/a.test.ts'), imports);
  fixtureGit(root, ['add', '-A', '--', ':!.base-worktree']);
  fixtureGit(root, ['-c', 'commit.gpgsign=false', 'commit', '-q', '-m', 'head']);
  return testOptions({ baselineRoot, projectRoot: root, analyzerName: 'mutation' });
}

async function run(options: QualityAreaOptions, outcomes: MutationOutcome[]) {
  const targets: (readonly string[] | undefined)[] = [];
  const findings = await runScopedMutation(options, {
    layout,
    exceptions: [],
    mutationReport: (_, requested) => {
      targets.push(requested);
      return Promise.resolve(outcomes.shift() ?? HEAD);
    },
    normalize: () => [],
  });
  return { findings, targets };
}

describe('a whole-project mutation run', () => {
  it('asks for every module and returns why it was skipped', async () => {
    const skipped = [{ ...FINDING, rule: 'mutation-timeout', identity: 'mutation-timeout' }];

    expect(await run(testOptions({}), [{ skipped }])).toEqual({
      findings: skipped,
      targets: [undefined],
    });
    expect(await run(testOptions({}), [HEAD])).toEqual({ findings: [], targets: [undefined] });
  });
});

describe('the base run of the tested modules', () => {
  it('drops the note that failing tests skipped it, and keeps any other', async () => {
    const skipped = [TESTS_FAILED_SKIPPED_RULE, 'mutation-timeout'].map((rule) => ({
      ...FINDING,
      rule,
      identity: rule,
    }));

    const { findings } = await run(changedTests(1), [HEAD, { skipped }]);

    expect(findings.map(({ rule }) => rule)).toEqual(['mutation-timeout']);
  });

  it('reports nothing when the base did not catch the mutant either', async () => {
    const { findings, targets } = await run(changedTests(1), [HEAD, HEAD]);

    expect([findings, targets.length]).toEqual([[], 2]);
  });

  it('counts the modules over the cap that it does not name', async () => {
    const { findings } = await run(changedTests(16), [{ report: {} }]);

    expect(findings.map(({ message }) => message)).toEqual([
      'The changed tests reach more than 10 production modules, so weaker tests were not checked in ' +
        'src/m10.ts, src/m11.ts, src/m12.ts, src/m13.ts, src/m14.ts and 1 more. Run `nitpicker --all` to mutate every module.',
    ]);
  });
});

describe('the tests that use a changed helper', () => {
  it('leave out a listed test file outside the project', () => {
    const options = changedTests(1);
    writeFileSync(path.join(options.projectRoot, 'test/helper.ts'), 'export {};\n');
    fixtureGit(options.projectRoot, ['add', '-A', '--', ':!.base-worktree']);
    fixtureGit(options.projectRoot, ['-c', 'commit.gpgsign=false', 'commit', '-q', '-m', 'helper']);
    const outside = {
      ...layout,
      isTestFile: (file: string) => file.startsWith('..') || layout.isTestFile(file),
      projectCodeFiles: () => ['../outside.test.ts'],
    };

    expect(testedSourceModules(options, outside).modules).toEqual(['src/m0.ts']);
  });
});
