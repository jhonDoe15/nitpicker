import { readFileSync } from 'node:fs';
import path from 'node:path';
import { Ajv2020 } from 'ajv/dist/2020.js';
import { describe, expect, it } from 'vitest';
import { runCli as nitpickerCli } from '../../../cli.mts';
import { PACKAGE_ROOT } from '../../../tooling/tool-resolution.mts';
import { policy } from '../../execution/test-support/analyzer-findings.mts';
import { fieldOf, fieldsOf, parseJson } from '../../../../shared/values/readers.mts';
import { captureOutput } from '../test-support/output-capture.mts';
import { writeFiles } from '../../git/test-support/fixture-files.mts';
import { fakeAnalyzer, useCliFixtures } from '../../../command/test-support/cli-harness.mts';
import type {
  FixtureAnalyzer,
  FixtureInvocationContext,
} from '../../../command/test-support/fixture-types.mts';

const { createRepository, makeOutputRoot, runCli } = useCliFixtures(nitpickerCli);

const validate = new Ajv2020({
  strict: true,
  strictTypes: false,
  strictRequired: false,
  allErrors: true,
}).compile(
  fieldsOf(
    parseJson(readFileSync(path.join(PACKAGE_ROOT, 'spec', 'json-output.schema.json'), 'utf8')),
  ),
);

const NOTE =
  'Error Prone did not start for main of module app: the engine ran every check that can report there.';
const REPORT =
  "process.stdout.write(JSON.stringify({ findings: [], runNotes: [{ tool: 'noted', message: process.argv[1] }] }));";

function notingAnalyzer(): FixtureAnalyzer {
  return {
    ...fakeAnalyzer('noted'),
    createInvocation({ policyRoot }: FixtureInvocationContext) {
      return { command: process.execPath, args: ['-e', REPORT, NOTE], cwd: policyRoot };
    },
  };
}

async function run(arguments_: readonly string[], edit: boolean) {
  const repository = createRepository({
    'quality-policy.json': policy(),
    'src/main/clean.ts': 'export const clean = true;\n',
  });
  if (edit) {
    writeFiles(repository.root, { 'src/main/clean.ts': 'export const clean = false;\n' });
  }
  const output = captureOutput();
  const outputRoot = makeOutputRoot();
  const exitCode = await runCli({
    arguments_: [
      ...(edit ? ['--base', repository.baseRef] : []),
      ...arguments_,
      '--json',
      '--output',
      outputRoot,
    ],
    currentProjectRoot: repository.root,
    analyzers: [notingAnalyzer()],
    snapshotAnalyzers: [notingAnalyzer()],
    stdout: output.stdout,
    stderr: output.stderr,
  });
  const result = parseJson(output.stdoutText.trim());
  expect(validate(result), JSON.stringify(validate.errors)).toBe(true);
  return { exitCode, result, report: readFileSync(path.join(outputRoot, 'report.txt'), 'utf8') };
}

describe('run notes of an analyzer', () => {
  it.each([
    ['a comparison', [], true],
    ['--all', ['--all'], false],
  ] as const)(
    'are listed in --json and under Notes in report.txt for %s, without failing it',
    async (_, arguments_, edit) => {
      const { exitCode, result, report } = await run(arguments_, edit);

      expect(exitCode).toBe(0);
      expect(fieldOf(result, 'notes')).toEqual([{ tool: 'noted', message: NOTE }]);
      const lines = report.trimEnd().split('\n');
      expect(lines.slice(lines.indexOf('Notes:'))).toEqual(['Notes:', `noted (head): ${NOTE}`]);
    },
  );
});
