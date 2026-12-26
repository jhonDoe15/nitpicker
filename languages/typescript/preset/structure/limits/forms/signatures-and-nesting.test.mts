import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { RULE_IDS } from '../../../../../../shared/policy.mts';
import { useTemporaryProjects } from '../../../test-support/temporary-projects.mts';
import {
  casesOf,
  filesOf,
  markedLines,
  type Reader,
  reportedLines,
} from './test-support/limit-cases.mts';

const { projectWith } = useTemporaryProjects('nitpicker-limit-forms-');
const READERS: readonly Reader[] =
  findEngine(process.env) === undefined ? ['node'] : ['engine', 'node'];

const GROUPS = [
  ['parameters a library fixes', RULE_IDS.functionParameters, 'fixed-signatures'],
  ['parameters the author chose', RULE_IDS.functionParameters, 'own-signatures'],
  ['nesting through list callbacks', RULE_IDS.functionControlNesting, 'nested-callbacks'],
  ['nesting that list callbacks do not add', RULE_IDS.functionControlNesting, 'flat-callbacks'],
] as const;

describe.each(READERS)('function limits, read by %s', (reader) => {
  describe.each(GROUPS)('%s', (_title, rule, group) => {
    const cases = casesOf(group);
    const expected = markedLines(cases);

    it.each([...cases])('%s', (file, text) => {
      const files = filesOf(new Map([[file, text]]));

      expect(reportedLines(projectWith(files), { rule, reader, files: [file] })[file]).toEqual(
        expected[file],
      );
    });
  });
});
