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

const { projectWith } = useTemporaryProjects('nitpicker-signature-shapes-');
const READERS: readonly Reader[] =
  findEngine(process.env) === undefined ? ['node'] : ['engine', 'node'];

const GROUPS = [
  ['parameter lists of other shapes', RULE_IDS.functionParameters, 'signature-shapes'],
  ['nesting outside any function', RULE_IDS.functionControlNesting, 'nesting-shapes'],
] as const;

describe.each(READERS)('other shapes, read by %s', (reader) => {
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
