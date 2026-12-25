import { chmodSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { withEngineNotices } from '../../../../../../shared/engine/notices/notice-scope.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import {
  fieldOf,
  fieldsOf,
  listOf,
  messageOf,
  parseJson,
} from '../../../../../../shared/values/readers.mts';
import { testOptions } from '../../../test-runners/test-support/test-options.mts';
import { type KnipOutcome, knipReports } from '../knip-run.mts';

const tree = scratchTrees('knip-engine-');

const SWITCH = 'NITPICKER_DEAD_CODE_ENGINE';
const REPORT = { issues: [{ file: 'src/lib.ts', files: [{ name: 'src/lib.ts' }] }] };
const FROM_KNIP: unknown = { issues: [], from: 'knip' };

function engineText(answer: string, status: number | 'killed'): string {
  return `#!/usr/bin/env node
const { writeFileSync } = require('node:fs');
writeFileSync(__dirname + '/seen.json', JSON.stringify(process.argv.slice(2)));
process.stdout.write(${JSON.stringify(answer)});
${
  status === 'killed'
    ? "process.kill(process.pid, 'SIGKILL');"
    : `process.stderr.write('engine words');
process.exitCode = ${String(status)};`
}
`;
}

function sortedRows(outcomes: readonly KnipOutcome[]): unknown[] {
  return outcomes.map((outcome) =>
    listOf(fieldOf(outcome, 'issues'))
      .map((row) =>
        Object.fromEntries(
          Object.entries(fieldsOf(row)).filter(
            ([, entry]) => !(Array.isArray(entry) && entry.length === 0),
          ),
        ),
      )
      .toSorted((left, right) => String(left['file']).localeCompare(String(right['file']))),
  );
}

function issueLines([first]: readonly KnipOutcome[]): string[] {
  return listOf(fieldOf(first, 'issues')).flatMap((row) =>
    Object.entries(fieldsOf(row))
      .filter(([kind]) => kind !== 'file')
      .flatMap(([kind, issues]) =>
        listOf(issues).map(
          (issue) => `${String(fieldOf(row, 'file'))} ${kind} ${String(fieldOf(issue, 'name'))}`,
        ),
      ),
  );
}

function withoutCommand(message: string): string {
  return message.replace(/: Command failed: .*$/su, '.');
}

type Run = {
  readonly answer?: string;
  readonly status?: number | 'killed';
  readonly environment?: Environment;
  readonly configs?: readonly Record<string, unknown>[];
};

type Ran = { readonly outcomes: readonly KnipOutcome[]; readonly seen: unknown };

async function ran({
  answer = '',
  status = 0,
  environment = {},
  configs = [{}],
}: Run): Promise<Ran> {
  const folder = tree({ engine: engineText(answer, status), 'app/package.json': '{}' });
  const engine = path.join(folder, 'engine');
  chmodSync(engine, 0o755);
  const projectRoot = path.join(folder, 'app');
  const outcomes = await knipReports(
    testOptions({
      projectRoot,
      liveProjectRoot: projectRoot,
      environment: { NITPICKER_ENGINE: engine, ...environment },
    }),
    configs,
    {
      host: ({ args }) => {
        for (const file of args.slice(1).filter((_, index) => index % 2 === 1)) {
          writeFileSync(file, JSON.stringify(FROM_KNIP));
        }
        return Promise.resolve({ status: 0, signal: undefined, stdout: '', stderr: '' });
      },
    },
  );
  const seen = path.join(folder, 'seen.json');
  return { outcomes, seen: existsSync(seen) ? parseJson(readFileSync(seen, 'utf8')) : undefined };
}

async function failureOf(run: Run): Promise<string> {
  try {
    await ran(run);
  } catch (error) {
    return messageOf(error);
  }
  return 'no failure';
}

describe("knip's reports from the engine", () => {
  it('takes one report per config and starts no knip', async () => {
    const answer = JSON.stringify({ reports: [REPORT, { issues: [] }], handBack: null });
    const { outcomes, seen } = await ran({ answer, configs: [{}, { entry: ['a.ts'] }] });
    expect(outcomes).toEqual([REPORT, { issues: [] }]);
    expect(seen).toEqual([
      'typescript-knip-report',
      '--dir',
      expect.stringMatching(/app$/u),
      '--config',
      expect.stringMatching(/-0\.json$/u),
      '--config',
      expect.stringMatching(/-1\.json$/u),
    ]);
  });

  it('has knip answer every config of a package the engine hands back', async () => {
    const answer = JSON.stringify({ handBack: ['catalogs'] });
    const { outcomes } = await ran({
      answer,
      configs: [{}, {}],
      environment: { [SWITCH]: 'required' },
    });
    expect(outcomes).toEqual([FROM_KNIP, FROM_KNIP]);
  });

  it('starts no engine when it is off or a config has a regular expression', async () => {
    const off = await ran({ environment: { [SWITCH]: 'off' } });
    expect(off).toEqual({ outcomes: [FROM_KNIP], seen: undefined });
    const pattern = { ignoreDependencies: [{ $nitpickerRegExp: ['^a', 'u'] }] };
    const encoded = await ran({ configs: [{}, pattern] });
    expect(encoded).toEqual({ outcomes: [FROM_KNIP, FROM_KNIP], seen: undefined });
  });

  it('has knip answer without an engine binary', async () => {
    const { outcomes } = await ran({ environment: { NITPICKER_ENGINE: 'off' } });
    expect(outcomes).toEqual([FROM_KNIP]);
    await expect(
      ran({ environment: { NITPICKER_ENGINE: 'off', [SWITCH]: 'required' } }),
    ).rejects.toThrow(`${SWITCH}=required, but there is no engine binary`);
  });

  it.each([
    ['it fails', { status: 2 }, 'typescript-knip-report ended with status 2: engine words'],
    [
      'it is killed',
      { status: 'killed' as const },
      'typescript-knip-report ended without a status',
    ],
    [
      'it writes no JSON',
      { answer: '' },
      'typescript-knip-report wrote no JSON: Unexpected end of JSON input',
    ],
    [
      'a report is missing',
      { answer: '{"reports":[]}' },
      'typescript-knip-report gave no report for each config',
    ],
    [
      'a report has no issues',
      { answer: '{"reports":[{}]}' },
      'typescript-knip-report gave no report for each config',
    ],
  ])(
    'has knip answer and says so when %s, unless the engine is required',
    async (_, run, reason) => {
      const noticed = await withEngineNotices(() => ran(run));
      expect(noticed.value.outcomes).toEqual([FROM_KNIP]);
      expect(noticed.failures).toEqual([]);
      expect(noticed.runNotes.map(({ message }) => withoutCommand(message))).toEqual([
        `The dead code checks ran in knip instead: ${reason}.`,
      ]);
      const required = await failureOf({ ...run, environment: { [SWITCH]: 'required' } });
      expect(withoutCommand(`${required}.`)).toBe(`${SWITCH}=required, but ${reason}.`);
    },
  );

  it('says nothing when the engine is off, missing or hands the package back', async () => {
    const quiet = await withEngineNotices(async () => {
      await ran({ answer: '{"handBack":["catalogs"]}' });
      await ran({ environment: { NITPICKER_ENGINE: 'off' } });
      await ran({ environment: { [SWITCH]: 'off' } });
    });
    expect(quiet.runNotes).toEqual([]);
  });
});

const BARREL = {
  'package.json': JSON.stringify({ name: 'app', private: true, dependencies: { left: '1.0.0' } }),
  'src/index.ts': "import 'missing';\nexport { used } from './lib';\n",
  'src/lib.ts': 'export const used = 1;\nexport const unused = 2;\n',
  'src/lost.ts': 'export const lost = 1;\n',
};

const CONFIG = { entry: ['src/index.ts'], project: ['src/**/*.ts'] };

const NO_KNIP = {
  host: () => Promise.reject(new Error('knip was asked')),
};

describe.skipIf(findEngine(process.env) === undefined)('the engine and knip', () => {
  it('give the same reports', async () => {
    const projectRoot = tree(BARREL);
    const configs = [CONFIG, { ...CONFIG, includeEntryExports: true }];
    const [engine = [], knip = []] = await Promise.all(
      ['required', 'off'].map((value) =>
        knipReports(
          testOptions({
            projectRoot,
            liveProjectRoot: projectRoot,
            environment: { ...process.env, [SWITCH]: value },
          }),
          configs,
          value === 'required' ? NO_KNIP : {},
        ),
      ),
    );
    expect(sortedRows(engine)).toEqual(sortedRows(knip));
    expect(issueLines(engine)).toEqual([
      'package.json dependencies left',
      'src/index.ts unlisted missing',
      'src/lib.ts exports unused',
      'src/lost.ts files src/lost.ts',
    ]);
  });
});
