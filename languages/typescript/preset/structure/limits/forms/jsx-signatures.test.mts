import { describe, expect, it } from 'vitest';
import { RULE_IDS } from '../../../../../../shared/policy.mts';
import { useTemporaryProjects } from '../../../test-support/temporary-projects.mts';
import { casesOf, filesOf, markedLines, reportedLines } from './test-support/limit-cases.mts';

const { projectWith } = useTemporaryProjects('nitpicker-jsx-signatures-');

describe('parameters of a JSX prop callback', () => {
  const cases = casesOf('jsx-signatures');
  const expected = markedLines(cases);

  it.each([...cases])('%s', (file, text) => {
    const files = filesOf(new Map([[file, text]]));
    const rule = RULE_IDS.functionParameters;

    expect(reportedLines(projectWith(files), { rule, files: [file] })[file]).toEqual(
      expected[file],
    );
  });
});
