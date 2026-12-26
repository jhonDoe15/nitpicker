import { describe, expect, it } from 'vitest';
import { stringMatching } from '../test-support/report-readers.mts';
import { runCli as nitpickerCli } from '../../cli.mts';
import { exactText } from '../../diff/reporting/test-support/output-expectations.mts';
import { commit } from '../../diff/git/test-support/git-repository.mts';
import {
  JAVA_CONFIG,
  unusedFieldConsoleEntry,
  unusedFieldFields,
  unusedFieldMessage,
  useGradleFixtures,
  useMavenFixtures,
} from './test-support/java-cli-harness.mts';
import { consoleRunNotes } from './test-support/run-notes.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { loadLanguages } from '../../languages/language-table.mts';

await loadLanguages(['java']);

describe.each([
  ['a Gradle build', useGradleFixtures, 'none'],
  ['a Maven build', useMavenFixtures, 'error-prone'],
] as const)(
  'nitpicker with "preset": "java" and a legacy inventory on %s',
  (_name, useFixtures, runNotes) => {
    const { repository, run } = useFixtures(nitpickerCli);
    const site = (name: string, count: number) => ({
      file: 'src/main/java/demo/A.java',
      rule: 'UnusedPrivateField',
      source: `fp:nitpicker/subject=Avoid unused field: ${name}`,
      count,
    });
    const inventory = (...sites: readonly object[]) => `${JSON.stringify({ sites })}\n`;
    it('baselines a site the inventory allows', async () => {
      const root = repository({ 'nitpicker.legacy.json': inventory(site('added', 1)) });
      writeFiles(root, {
        'violations.txt': 'Avoid unused field: legacy\nAvoid unused field: added\n',
      });
      commit(root, 'add a baselined violation');
      expect((await run(root)).exitCode).toBe(0);
    });
    it('still fails a site the inventory does not list', async () => {
      const root = repository({
        'nitpicker.legacy.json': inventory(site('added', 1)),
        'violations.txt': 'Avoid unused field: legacy\nAvoid unused field: added\n',
      });
      writeFiles(root, {
        'violations.txt':
          'Avoid unused field: legacy\nAvoid unused field: added\nAvoid unused field: other\n',
      });
      commit(root, 'add an unlisted violation');
      const result = await run(root);
      expect({ exitCode: result.exitCode, output: result.text }).toEqual({
        exitCode: 1,
        output: stringMatching(exactText`Base: comparison-base (argument)

Quality gate summary
✖ 1 new enforceable violation
${unusedFieldConsoleEntry('other', 5)}
${consoleRunNotes(runNotes)}Full diagnostics: /tmp/nitpicker-java-out-${/[A-Za-z0-9]{6}/}/reports/report.txt
`),
      });
      expect(result.json('new-findings.json')).toEqual([
        {
          tool: 'pmd',
          rule: 'UnusedPrivateField',
          path: 'src/main/java/demo/A.java',
          identity: 'fp:nitpicker/subject=Avoid unused field: other',
          message: unusedFieldMessage('other'),
          ...unusedFieldFields(),
          classification: 'enforceable',
          location: { line: 5 },
        },
      ]);
    });
    it('fails with baseline-expansion when head raises an allowance over base', async () => {
      const root = repository({ 'nitpicker.legacy.json': inventory(site('legacy', 1)) });
      writeFiles(root, { 'nitpicker.legacy.json': inventory(site('legacy', 2)) });
      commit(root, 'raise the allowance');

      const result = await run(root);

      expect({ exitCode: result.exitCode, output: result.text }).toEqual({
        exitCode: 1,
        output: stringMatching(exactText`Base: comparison-base (argument)

Quality gate summary
✖ 1 new enforceable violation
  src/main/java/demo/A.java
    Legacy allowance increased from 1 to 2 for UnusedPrivateField [java/baseline-expansion]
${consoleRunNotes(runNotes)}Full diagnostics: /tmp/nitpicker-java-out-${/[A-Za-z0-9]{6}/}/reports/report.txt
`),
      });
      expect(result.json('new-findings.json')).toEqual([
        {
          tool: 'java',
          rule: 'baseline-expansion',
          path: 'src/main/java/demo/A.java',
          identity: 'site:b9e81f40e951757c28a763fd',
          message: 'Legacy allowance increased from 1 to 2 for UnusedPrivateField',
          classification: 'enforceable',
        },
      ]);
    });
    it('honours a custom inventory path from "legacyInventory"', async () => {
      const root = repository({
        'nitpicker.config.json': `${JSON.stringify({ ...JAVA_CONFIG, legacyInventory: 'config/legacy.json' })}\n`,
        'config/legacy.json': inventory(site('added', 1)),
      });
      writeFiles(root, {
        'violations.txt': 'Avoid unused field: legacy\nAvoid unused field: added\n',
      });
      commit(root, 'add a baselined violation');

      expect((await run(root)).exitCode).toBe(0);
    });
    it('treats a new inventory entry on head as an expansion', async () => {
      const root = repository();
      writeFiles(root, {
        'violations.txt': 'Avoid unused field: legacy\nAvoid unused field: added\n',
        'nitpicker.legacy.json': inventory(site('added', 1)),
      });
      commit(root, 'baseline a new violation by editing the inventory');

      const result = await run(root);

      expect(result.exitCode).toBe(1);
      expect(result.json('new-findings.json')).toEqual([
        {
          tool: 'java',
          rule: 'baseline-expansion',
          path: 'src/main/java/demo/A.java',
          identity: 'site:641b8b393b3df93c1ab9d0f7',
          message: 'Legacy allowance increased from 0 to 1 for UnusedPrivateField',
          classification: 'enforceable',
        },
      ]);
    });
  },
);
