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
import { type KnipOutcome, knipReports, loadedKnipReport } from '../knip-run.mts';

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

function engineProject({ answer = '', status = 0, environment = {} }: Run) {
  const folder = tree({ engine: engineText(answer, status), 'app/package.json': '{}' });
  const engine = path.join(folder, 'engine');
  chmodSync(engine, 0o755);
  const projectRoot = path.join(folder, 'app');
  const options = testOptions({
    projectRoot,
    liveProjectRoot: projectRoot,
    environment: { NITPICKER_ENGINE: engine, ...environment },
  });
  const seen = path.join(folder, 'seen.json');
  return {
    options,
    seenArguments: () => (existsSync(seen) ? parseJson(readFileSync(seen, 'utf8')) : undefined),
  };
}

async function ran({ configs = [{}], ...run }: Run): Promise<Ran> {
  const { options, seenArguments } = engineProject(run);
  const outcomes = await knipReports(options, configs, {
    host: ({ args }) => {
      for (const file of args.slice(1).filter((_, index) => index % 2 === 1)) {
        writeFileSync(file, JSON.stringify(FROM_KNIP));
      }
      return Promise.resolve({ status: 0, signal: undefined, stdout: '', stderr: '' });
    },
  });
  return { outcomes, seen: seenArguments() };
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

  it('says what the engine hands the package back for', async () => {
    const noticed = await withEngineNotices(() =>
      ran({ answer: '{"handBack":["catalogs","code owners"]}' }),
    );
    expect(noticed.value.outcomes).toEqual([FROM_KNIP]);
    expect(noticed.runNotes.map(({ message }) => message)).toEqual([
      'The dead code checks ran in knip instead: the engine does not read catalogs, code owners as knip does.',
    ]);
  });

  it('says nothing when the engine is off or missing', async () => {
    const quiet = await withEngineNotices(async () => {
      await ran({ environment: { NITPICKER_ENGINE: 'off' } });
      await ran({ environment: { [SWITCH]: 'off' } });
    });
    expect(quiet.runNotes).toEqual([]);
  });
});

describe('the report with the files that code loads', () => {
  const folders = [{ by: 'src/run.ts', entries: ['src/jobs/*.ts'] }];

  it('comes from one engine call that names the used loaders', async () => {
    const answer = JSON.stringify({ reports: [REPORT], loaded: ['src/run.ts'], handBack: null });
    const { options, seenArguments } = engineProject({ answer });
    expect(await loadedKnipReport(options, {}, folders)).toEqual({
      report: REPORT,
      loaders: ['src/run.ts'],
    });
    expect(seenArguments()).toEqual([
      'typescript-knip-report',
      '--dir',
      expect.stringMatching(/app$/u),
      '--config',
      expect.stringMatching(/-0\.json$/u),
      '--loaded',
      expect.stringMatching(/loaded\.json$/u),
    ]);
  });

  it('is left to knip when the engine hands the package back', async () => {
    const { options } = engineProject({ answer: JSON.stringify({ handBack: ['catalogs'] }) });
    expect(await loadedKnipReport(options, {}, folders)).toBeUndefined();
  });
});

const BARREL = {
  'package.json': JSON.stringify({ name: 'app', private: true, dependencies: { left: '1.0.0' } }),
  'src/index.ts': "import 'missing';\nexport { used } from './lib';\n",
  'src/lib.ts': 'export const used = 1;\nexport const unused = 2;\n',
  'src/lost.ts': 'export const lost = 1;\n',
};

const VITEST = {
  'package.json': JSON.stringify({
    name: 'app',
    private: true,
    type: 'module',
    scripts: { test: 'vitest' },
    devDependencies: { vitest: '4.0.0' },
  }),
  'vitest.config.mts':
    "const kind = 'spec';\nexport default { test: { include: [`src/**/*.${kind}.ts`] } };\n",
  'src/index.ts': "export { used } from './lib';\n",
  'src/lib.ts': 'export const used = 1;\nexport const unused = 2;\n',
  'src/lib.spec.ts': "import './helper';\n",
  'src/helper.ts': 'export {};\n',
  'src/lost.ts': 'export const lost = 1;\n',
};

const NAMED = {
  'package.json': JSON.stringify({ name: 'app', private: true, devDependencies: { left: '1' } }),
  'tsconfig.json': '{ "include": ["types"], "exclude": ["types/old"] }\n',
  'src/index.ts': [
    "import { execSync, fork } from 'node:child_process';",
    "import { register } from 'node:module';",
    "import path from 'node:path';",
    "import type { Shape } from './shapes.js';",
    "/** @type {import('./typed').T} */",
    'export const shape: Shape = {};',
    "// import('./comment')",
    "require.resolve('./resolved');",
    "import.meta.resolve('./meta.ts');",
    "new URL('./url.ts', import.meta.url);",
    "register('./hooks.mts', import.meta.url);",
    "fork(path.join(__dirname, 'forked.ts'));",
    "execSync('tool && node ./job.ts');",
    '',
  ].join('\n'),
  'src/shapes.d.ts': 'export interface Shape {}\nexport interface Other {}\n',
  'src/typed.ts': 'export type T = 1;\nexport type U = 2;\n',
  'src/comment.ts': 'export {};\n',
  'src/resolved.ts': 'export const a = 1;\n',
  'src/meta.ts': 'export const a = 1;\n',
  'src/url.ts': 'export const a = 1;\n',
  'src/hooks.mts': 'export const a = 1;\n',
  'src/forked.ts': 'export const a = 1;\n',
  'src/job.ts': 'export const a = 1;\n',
  'src/ambient.d.ts': 'declare const a: string;\n',
  'src/exports.d.ts': 'export interface A {}\n',
  'types/b.d.ts': "import '../src/of-types';\nexport declare const b: string;\n",
  'types/old/c.d.ts': 'export declare const c: string;\n',
  'src/of-types.ts': 'export const a = 1;\n',
  'tools/gen/a.ts': 'export {};\n',
  'tools/b.ts': 'export {};\n',
};

const CONFIG = {
  entry: ['src/index.ts'],
  project: ['{src,types,tools}/**/*.{ts,mts}'],
  ignoreWorkspaces: ['tools/gen'],
};

const NO_KNIP = {
  host: () => Promise.reject(new Error('knip was asked')),
};

describe.skipIf(findEngine(process.env) === undefined)('the engine and knip', () => {
  it.each([
    [
      'a package',
      BARREL,
      [
        'package.json dependencies left',
        'src/index.ts unlisted missing',
        'src/lib.ts exports unused',
        'src/lost.ts files src/lost.ts',
      ],
    ],
    [
      'a package whose Vitest config is code',
      VITEST,
      [
        'package.json binaries vitest',
        'package.json devDependencies vitest',
        'src/lib.ts exports unused',
        'src/lost.ts files src/lost.ts',
      ],
    ],
    [
      'a package that names its files in many ways',
      NAMED,
      [
        'package.json devDependencies left',
        'src/comment.ts files src/comment.ts',
        'src/exports.d.ts files src/exports.d.ts',
        'src/index.ts binaries tool',
        'src/of-types.ts exports a',
        'src/shapes.d.ts types Other',
        'src/typed.ts types U',
        'tools/b.ts files tools/b.ts',
        'types/old/c.d.ts files types/old/c.d.ts',
      ],
    ],
  ])('give the same reports for %s', async (_, files, lines) => {
    const projectRoot = tree(files);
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
    expect(issueLines(engine).toSorted()).toEqual(lines);
  });
});
