import { describe, expect, it } from 'vitest';
import { RULE_IDS } from '../../../../../../shared/policy.mts';
import { useTemporaryProjects } from '../../../test-support/temporary-projects.mts';
import { casesOf, filesOf, markedLines, reportedLines } from './test-support/limit-cases.mts';

const { projectWith } = useTemporaryProjects('nitpicker-limit-forms-');

const GROUPS = [
  ['parameters a library fixes', RULE_IDS.functionParameters, 'fixed-signatures'],
  ['parameters the author chose', RULE_IDS.functionParameters, 'own-signatures'],
  ['nesting through list callbacks', RULE_IDS.functionControlNesting, 'nested-callbacks'],
  ['nesting that list callbacks do not add', RULE_IDS.functionControlNesting, 'flat-callbacks'],
] as const;

describe('function limits', () => {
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
