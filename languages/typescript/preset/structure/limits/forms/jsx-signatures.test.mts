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

const { projectWith } = useTemporaryProjects('nitpicker-jsx-signatures-');
const READERS: readonly Reader[] =
  findEngine(process.env) === undefined ? ['node'] : ['engine', 'node'];

describe.each(READERS)('parameters of a JSX prop callback, read by %s', (reader) => {
  const cases = casesOf('jsx-signatures');
  const expected = markedLines(cases);

  it.each([...cases])('%s', (file, text) => {
    const files = filesOf(new Map([[file, text]]));
    const rule = RULE_IDS.functionParameters;

    expect(reportedLines(projectWith(files), { rule, reader, files: [file] })[file]).toEqual(
      expected[file],
    );
  });
});
