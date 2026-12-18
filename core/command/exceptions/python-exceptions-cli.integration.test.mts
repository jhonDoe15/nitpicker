import { describe, expect, it } from 'vitest';
import { validateConfig } from '../../configuration/validate.mts';
import { RULE_IDS } from '../../../shared/policy.mts';
import { runCli as nitpickerCli } from '../../cli.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { commit } from '../../diff/git/test-support/git-repository.mts';
import { enforceableRules as enforceable } from '../test-support/report-readers.mts';
import { LEGACY_VIOLATION, usePythonFixtures } from '../python/test-support/python-cli-harness.mts';
import { loadLanguages } from '../../languages/language-table.mts';

await loadLanguages(['python']);

const { pythonRepository, run } = usePythonFixtures(nitpickerCli);

describe('exceptions with "preset": "python"', () => {
  const config = (...entries: readonly object[]) =>
    `${JSON.stringify(validateConfig({ preset: 'python', exceptions: entries }))}\n`;
  const lifted = {
    rule: RULE_IDS.functionParameters,
    paths: ['src/demo/a.py'],
    function: 'Service.wide',
    reason: 'A reviewed reason.',
  };
  const wide = {
    file: 'src/demo/a.py',
    name: 'Service.wide',
    start: 4,
    end: 5,
    lines: 2,
    statements: 1,
    maxControlNesting: 0,
    parameters: 4,
  };
  const SOURCE = 'import os\n\n\ndef value():\n    return 2\n';

  it('fails the same wide method without the exception', async () => {
    const root = pythonRepository();
    writeFiles(root, { 'src/demo/a.py': SOURCE, 'structure-data.json': JSON.stringify([wide]) });
    commit(root, 'add a wide method');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(enforceable(result)).toEqual([['function-parameters-limit', 'Service.wide']]);
  });

  it('lifts a method with an exception added in the same change', async () => {
    const root = pythonRepository();
    writeFiles(root, {
      'nitpicker.config.json': config(lifted),
      'src/demo/a.py': SOURCE,
      'structure-data.json': JSON.stringify([wide]),
    });
    commit(root, 'add a wide method and its exception');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(0);
    expect(enforceable(result)).toEqual([]);
  });

  it('keeps a legacy wide method unchanged when the change removes the exception', async () => {
    const root = pythonRepository({
      'nitpicker.config.json': config(lifted),
      'src/demo/a.py': SOURCE,
      'structure-data.json': JSON.stringify([wide]),
    });
    writeFiles(root, { 'nitpicker.config.json': config(), 'src/demo/b.py': 'VALUE = 1\n' });
    commit(root, 'drop the exception');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(0);
    expect(enforceable(result)).toEqual([]);
  });

  it('keeps a legacy print unchanged when the change removes the python.exceptions entry that lifted it', async () => {
    const lintedConfig = (...entries: readonly object[]) =>
      `${JSON.stringify(validateConfig({ preset: 'python', python: { exceptions: entries } }))}\n`;
    const root = pythonRepository({
      'nitpicker.config.json': lintedConfig({
        rule: 'T201',
        paths: ['scripts/**'],
        reason: 'A reviewed reason.',
      }),
      'violations.txt': `${LEGACY_VIOLATION}T201|scripts/run.py|\`print\` found\n`,
    });
    writeFiles(root, { 'nitpicker.config.json': lintedConfig(), 'src/demo/b.py': 'VALUE = 1\n' });
    commit(root, 'drop the exception');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(0);
    expect(enforceable(result)).toEqual([]);
  });
});
