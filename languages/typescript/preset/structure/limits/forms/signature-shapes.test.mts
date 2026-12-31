import { describe, expect, it } from 'vitest';
import { RULE_IDS } from '../../../../../../shared/policy.mts';
import { useTemporaryProjects } from '../../../test-support/temporary-projects.mts';
import { casesOf, filesOf, markedLines, reportedLines } from './test-support/limit-cases.mts';

const { projectWith } = useTemporaryProjects('nitpicker-signature-shapes-');

const GROUPS = [
  ['parameter lists of other shapes', RULE_IDS.functionParameters, 'signature-shapes'],
  ['nesting outside any function', RULE_IDS.functionControlNesting, 'nesting-shapes'],
] as const;

describe('other shapes', () => {
  describe.each(GROUPS)('%s', (_title, rule, group) => {
    const cases = casesOf(group);
    const expected = markedLines(cases);

    it.each([...cases])('%s', (file, text) => {
      const files = filesOf(new Map([[file, text]]));

      expect(reportedLines(projectWith(files), { rule, files: [file] })[file]).toEqual(
        expected[file],
      );
    });
  });
});
