import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { resolveHeadPolicy } from '../../../languages/typescript/preset/head-policy.mts';
import { snapshotPolicy } from '../resolve.mts';
import { withHeadPolicy } from '../../../languages/java/adapters/java-runner.mts';
import { readOptions } from '../../../languages/java/adapters/options/java-read-options.mts';
import { withHeadCheckoutFacts } from '../../../languages/typescript/preset/head-policy/head-checkout-facts.mts';
import { HEADER, PALANTIR_CODE, javaFiles } from '../test-support/java-style-fixtures.mts';
import type { Files } from '../test-support/java-style-fixtures.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';
import { loadAllLanguages } from '../../languages/language-table.mts';

await loadAllLanguages();

const { createGitRepository } = useGitFixtures();
const SHORT = 'class A {\n    void run() {\n        run();\n    }\n}\n';

function resolved(
  config: NitpickerConfig,
  files: Files,
): { policy: Record<string, unknown>; printed: string } {
  const { root } = createGitRepository(files);
  const chunks: string[] = [];
  const policy = snapshotPolicy({
    config,
    currentProjectRoot: root,
    headPolicy: resolveHeadPolicy(config, root),
    stdout: { write: (chunk) => chunks.push(chunk) },
  });
  return { policy, printed: chunks.join('') };
}

const PALANTIR_PROJECT = {
  ...javaFiles(PALANTIR_CODE, 10),
  ...Object.fromEntries(
    Array.from({ length: 30 }, (_, index) => [`src/main/java/b/B${String(index)}.java`, SHORT]),
  ),
};

describe('a formatter that only the files vote for', () => {
  it('prints how many sampled files voted, and that a failing check drops it', () => {
    expect(resolved({ preset: 'java' }, PALANTIR_PROJECT).printed).toBe(
      HEADER +
        '  Java formatter: palantir-java-format, of 40 sampled Java files, 10 had wrapped code to vote on; its format check is dropped if most files fail it (used by 10 of 10 measured files)\n' +
        '  Java indentation: 4 spaces (from palantir-java-format)\n' +
        '  Java line length: 120 columns (from palantir-java-format)\n',
    );
  });

  it.each([
    ['head', (policy: Record<string, unknown>) => policy],
    ['base checkout', (policy: Record<string, unknown>) => withHeadCheckoutFacts({}, policy)],
  ])('tells the Java run of the %s that the vote chose the formatter', (_side, carried) => {
    const java = withHeadPolicy(
      { preset: 'java' },
      carried(resolved({ preset: 'java' }, PALANTIR_PROJECT).policy),
    );

    expect([java.javaStyle, readOptions(java)['javaStyleVoted']]).toEqual(['palantir', true]);
  });

  it.each([
    ['pinned', { preset: 'java', conventions: { 'java.formatter': 'palantir' } }, PALANTIR_PROJECT],
    [
      'declared',
      { preset: 'java' },
      { 'build.gradle': 'spotless { java { palantirJavaFormat() } }', ...PALANTIR_PROJECT },
    ],
  ])('leaves a %s formatter unmarked', (_case, config: NitpickerConfig, files: Files) => {
    const { policy, printed } = resolved(config, files);

    expect([
      withHeadPolicy({ preset: 'java' }, policy).javaStyleVoted,
      printed.includes('sampled Java files'),
    ]).toEqual([undefined, false]);
  });
});
