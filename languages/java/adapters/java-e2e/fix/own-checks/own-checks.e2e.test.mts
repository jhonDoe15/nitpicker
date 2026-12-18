import { describe, expect, it } from 'vitest';
import { useFixProject } from '../../../../../../core/fix/test-support/fix-project.mts';
import {
  ALL_RULES,
  BUILDS,
  expectedOutcome,
  outcomeOf,
  ownCheckRepository,
} from '../../test-support/own-checks/own-check-projects.mts';
import { loadLanguages } from '../../../../../../core/languages/language-table.mts';

await loadLanguages(['java']);

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const { fix } = useFixProject();

async function fixWith(
  tool: 'gradle' | 'maven',
  cliArguments: readonly string[],
): ReturnType<typeof fix> {
  return await fix({
    ...ownCheckRepository({ build: BUILDS[tool], config: { preset: 'java' } }),
    cliArguments: ['--fix', '--no-cache', ...cliArguments],
  });
}

describe.skipIf(!enabled).each(['gradle', 'maven'] as const)(
  'nitpicker --fix with the fix-only Error Prone checks on a %s project',
  (tool) => {
    it('applies the safe checks and leaves the review checks alone', async () => {
      const result = await fixWith(tool, []);

      expect(outcomeOf(result), result.stdout + result.stderr).toEqual(
        expectedOutcome({ withReview: false }),
      );
      expect(result.toolErrors()).toEqual([]);
    });
    it('applies every check once its rule is named', async () => {
      const result = await fixWith(tool, ALL_RULES);

      expect(outcomeOf(result), result.stdout + result.stderr).toEqual(
        expectedOutcome({ withReview: true }),
      );
      expect(result.toolErrors()).toEqual([]);
    });
  },
);
