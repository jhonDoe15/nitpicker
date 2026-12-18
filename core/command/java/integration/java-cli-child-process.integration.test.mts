import { describe, expect, it } from 'vitest';
import { runCli as nitpickerCli } from '../../../cli.mts';
import { commit } from '../../../diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../diff/git/test-support/fixture-files.mts';
import {
  unusedFieldFields,
  unusedFieldMessage,
  useGradleFixtures,
} from '../test-support/java-cli-harness.mts';
import { loadLanguages } from '../../../languages/language-table.mts';

await loadLanguages(['java']);

const EMPTY_JDEPS = { 'jdeps/jdeps.txt': '', 'jdeps/jdeps-classes.txt': '' };

describe('nitpicker with "preset": "java" running the analyzers as child processes', () => {
  const { run, ...fixtures } = useGradleFixtures(nitpickerCli);

  it('fails on a new enforceable finding of a Gradle build', async () => {
    const root = fixtures.repository(EMPTY_JDEPS);
    writeFiles(root, {
      'violations.txt': 'Avoid unused field: legacy\nAvoid unused field: added\n',
    });
    commit(root, 'add violation');

    const result = await run(root, [], { subprocess: true });

    expect(result.exitCode, result.text).toBe(1);
    expect(result.json('new-findings.json')).toEqual([
      {
        tool: 'pmd',
        rule: 'UnusedPrivateField',
        path: 'src/main/java/demo/A.java',
        identity: 'fp:nitpicker/subject=Avoid unused field: added',
        message: unusedFieldMessage('added'),
        ...unusedFieldFields(),
        classification: 'enforceable',
        location: { line: 4 },
      },
    ]);
  });
});
