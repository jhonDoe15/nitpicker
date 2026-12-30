import { createHash } from 'node:crypto';
import { appendFileSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { findEngine } from '../../../../../../../shared/engine/engine-binary.mts';
import {
  engineFindings,
  isWithoutTypes,
  type EngineFinding,
} from '../../../../../../../shared/engine/engine-rows.mts';
import { runEngineSync } from '../../../../../../../shared/engine/engine-run.mts';
import { HEAD_POLICY_ENV } from '../../../../../../../shared/head-policy.mts';
import type { Environment } from '../../../../../../../shared/processes/environment.mts';
import { parseJson, type Fields } from '../../../../../../../shared/values/readers.mts';
import {
  configuredCompiler,
  nativeCompilerPath,
} from '../../../../../adapters/typed-engine/compiler-binary.mts';
import { conditionsHold, engineSettings } from '../../../engine/engine-requests.mts';
import { ENGINE_PLUGIN_RULES } from '../../../engine/engine-rules.mts';
import { TEST_SOURCES } from '../../../engine/facts/test-sources-fact.mts';
import { REPOSITORY, placed, projectOf, withWritten, type PlacedCase } from './case-files.mts';
import type { EngineCase } from './engine-case.mts';

export type Answer = {
  readonly tested: EngineCase;
  readonly findings: readonly EngineFinding[];
};

type AskedRules = {
  readonly names: readonly string[];
  readonly policy: Fields;
  readonly options?: Readonly<Record<string, readonly unknown[]>>;
  readonly cwd?: string;
};

type Call = { readonly cases: readonly PlacedCase[]; readonly lines: readonly string[] };

const TIMEOUT_MS = 60_000;

function environmentWith(policy: Fields, scratch: string): Environment {
  if (Object.keys(policy).length === 0) {
    return process.env;
  }
  const text = JSON.stringify(policy);
  const file = path.join(scratch, `${createHash('sha256').update(text).digest('hex')}.json`);
  writeFileSync(file, text);
  return { ...process.env, [HEAD_POLICY_ENV]: file };
}

function asksOnlyTestSources(name: string): boolean {
  return ENGINE_PLUGIN_RULES.get(name)?.settings === TEST_SOURCES.settings;
}

function folderListing(root: string, scratch: string): string {
  const file = path.join(scratch, 'test-sources.tsv');
  writeFileSync(file, `${root.replaceAll('\\', '/')}\n`);
  return file;
}

function settingsOf(
  { names, policy, options = {}, cwd = process.cwd() }: AskedRules,
  { tested, linted, root }: PlacedCase,
  scratch: string,
): string[] {
  const caseRoot = cwd === process.cwd() ? root : cwd;
  const known = caseRoot === REPOSITORY ? names.filter(asksOnlyTestSources) : [];
  const rules = names
    .filter((name) => !known.includes(name))
    .map((name): [string, unknown[]] => [
      `nitpicker/${name}`,
      ['error', ...(options[name] ?? tested.options)],
    ]);
  return [
    ...known.map((name) => `${name}.test-sources=${folderListing(caseRoot, scratch)}`),
    ...engineSettings({
      rules: Object.fromEntries(rules),
      filename: linted,
      chosen: new Set(rules.map(([id]) => id)),
      project: {
        root: caseRoot,
        environment: environmentWith({ ...policy, ...tested.policy }, scratch),
        globals: tested.globals,
      },
    }),
  ];
}

function typeArguments(project: string | undefined): string[] {
  const environment = process.env;
  const compiler =
    project === undefined
      ? undefined
      : nativeCompilerPath({ compiler: configuredCompiler(environment), environment });
  return project === undefined || compiler === undefined
    ? []
    : ['--compiler', compiler, '--project', project];
}

function callsOf(cases: readonly PlacedCase[]): PlacedCase[][] {
  const calls: { names: Set<string>; cases: PlacedCase[] }[] = [];
  for (const one of cases) {
    const key = JSON.stringify(one.project ?? '');
    const call = calls.find(({ names }) => names.has(key) && !names.has(one.shown));
    if (call === undefined) {
      calls.push({ names: new Set([key, one.shown]), cases: [one] });
    } else {
      call.names.add(one.shown);
      call.cases.push(one);
    }
  }
  return calls.map((call) => call.cases);
}

function rowsOf({ names }: AskedRules, { cases, lines }: Call, scratch: string): EngineFinding[] {
  const rules = names.join(',');
  const list = path.join(scratch, 'files');
  writeFileSync(list, '');
  for (const line of lines) {
    appendFileSync(list, `${line}\n`);
  }
  const types = typeArguments(cases[0]?.project);
  const run = runEngineSync(['typescript-lint', '--files', list, '--rules', rules, ...types], {
    binary: findEngine(process.env),
    cwd: scratch,
    timeoutMs: TIMEOUT_MS,
    environment: process.env,
  });
  if (run.status !== 0) {
    throw new Error(`The engine failed on the cases of ${rules}: ${run.stderr}`);
  }
  return engineFindings(parseJson(run.stdout));
}

function answersOf(asked: AskedRules, cases: readonly PlacedCase[], scratch: string): Answer[] {
  const lines = cases.map((one) =>
    withWritten([one], () => [one.file, one.shown, ...settingsOf(asked, one, scratch)].join('\t')),
  );
  const rows = withWritten(cases, () => rowsOf(asked, { cases, lines }, scratch));
  return cases.map(({ tested, shown, linted }) => ({
    tested,
    findings: rows.filter(
      (row) => row.file === shown && conditionsHold(row.rule, row.conditions, linted),
    ),
  }));
}

export function engineAnswers(asked: AskedRules, cases: readonly EngineCase[]): Answer[] {
  const scratch = mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-cases-'));
  try {
    return callsOf(cases.map((tested, index) => placed(tested, index, scratch))).flatMap((call) =>
      answersOf(asked, call, scratch),
    );
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

function isFinding(row: EngineFinding, tested: EngineCase): boolean {
  if (!(row.rule.startsWith('!') || row.rule.startsWith('_'))) {
    return true;
  }
  if (isWithoutTypes(row) && projectOf(tested) === undefined) {
    return false;
  }
  throw new Error(`The engine did not check the case: ${row.rule} ${row.message}`);
}

/** What the engine reports on the case; an error when it did not check it. */
export function findingsOf({ tested, findings }: Answer): EngineFinding[] {
  return findings.filter((row) => isFinding(row, tested));
}
