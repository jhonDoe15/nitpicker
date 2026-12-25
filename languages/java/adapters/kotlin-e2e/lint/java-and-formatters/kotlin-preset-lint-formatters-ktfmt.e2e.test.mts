import { describe, expect, it } from 'vitest';
import { diffOf, fromTool, kotlinE2eEnabled } from '../../__tests__/kotlin-e2e-project.mts';
import { summarize } from '../../../../../../shared/test-support/findings-by-rule.mts';
import { useKotlinLintProject, BAD_FINDINGS } from '../../__tests__/kotlin-lint-project.mts';

describe.skipIf(!kotlinE2eEnabled)('Kotlin preset ktfmt end to end', () => {
  const fixture = useKotlinLintProject();
  it('checks formatting with ktfmt when configured, accepting code in its style', () => {
    const result = diffOf(fixture.project, 'ktfmt', {
      policy: { preset: 'kotlin', kotlinFormatter: 'ktfmt' },
    });

    expect(summarize(result.newEnforceable.filter(({ tool }) => tool !== 'pit'))).toEqual(
      [...BAD_FINDINGS, 'ktfmt format Bad.kt'].sort(),
    );
    expect([...new Set(fromTool(result.newEnforceable, 'pit'))]).toEqual([
      'pit mutant-nocoverage Bad.kt',
      'pit mutant-nocoverage Meta.kt',
    ]);
    expect(fromTool(result.unchangedFindings, 'ktfmt')).toEqual(
      ['Greeter', 'GreeterTest', 'Legacy'].map((name) => `ktfmt format ${name}.kt`),
    );
  });
});
