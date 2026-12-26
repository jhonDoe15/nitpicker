import { mkdtemp, open, rm } from 'node:fs/promises';
import path from 'node:path';
import type { ESLint } from 'eslint';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../../core/tooling/temporary-files.mts';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import {
  type EngineFinding,
  isParseFailure,
  parsedFiles,
  fallbackLines,
  readEngineFindings,
  type Trace,
  traceArguments,
  traceLines,
} from '../../../../../shared/engine/engine-rows.mts';
import { runEngine } from '../../../../../shared/engine/engine-run.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { fieldOf, fieldsOf } from '../../../../../shared/values/readers.mts';
import {
  conditionsHold,
  engineRuleName,
  engineSettings,
  runsOnEngine,
} from '../../eslint-plugin/engine/engine-requests.mts';
import type { LintMessage, LintResult } from '../../../adapters/oxlint/plan/oxlint-shapes.mts';
import { assertKnownOptions } from '../../../adapters/oxlint/run/requests/engine-requests.mts';
import {
  noteFailedEngine,
  noteMissingEngine,
} from '../../../../../shared/engine/notices/notice-scope.mts';

type Rules = Readonly<Record<string, unknown>>;
type Planned = { readonly file: string; readonly rules: Rules };
type ConfigSource = Pick<ESLint, 'isPathIgnored' | 'calculateConfigForFile'>;
type EngineLint = {
  readonly eslint: ConfigSource;
  readonly root: string;
  readonly files: readonly string[];
  readonly environment: Environment;
  readonly trace?: Trace | undefined;
};
type UnparsedFile = { readonly file: string; readonly reason: string };
export type EngineLinted = {
  readonly results: readonly LintResult[];
  readonly unparsed: readonly UnparsedFile[];
};

const STANDARDS_STEP = {
  step: 'coding-standards',
  tool: 'coding-standards',
  label: 'ESLint or oxlint',
  unchecked: 'The coding-standards rules',
};
const NOTHING_LINTED: EngineLinted = { results: [], unparsed: [] };

const SEVERITIES: Readonly<Record<string, number>> = { off: 0, warn: 1, error: 2 };

function severityOf(setting: unknown): number {
  const level: unknown = Array.isArray(setting) ? setting[0] : setting;
  return typeof level === 'number' ? level : (SEVERITIES[String(level)] ?? 0);
}

function enabledRules(config: unknown): Rules {
  return Object.fromEntries(
    Object.entries(fieldsOf(fieldOf(config, 'rules'))).filter(
      ([, setting]) => severityOf(setting) > 0,
    ),
  );
}

async function planned(eslint: ConfigSource, file: string): Promise<Planned> {
  if (await eslint.isPathIgnored(file)) {
    return { file, rules: {} };
  }
  const config: unknown = await eslint.calculateConfigForFile(file);
  return { file, rules: enabledRules(config) };
}

function messageOf(finding: EngineFinding, setting: unknown): LintMessage {
  return {
    ruleId: finding.rule,
    message: finding.message,
    severity: severityOf(setting),
    line: finding.line,
    column: finding.column,
    ...(finding.end === undefined
      ? {}
      : { endLine: finding.end.line, endColumn: finding.end.column }),
  };
}

function byPlace(left: LintMessage, right: LintMessage): number {
  return left.line - right.line || left.column - right.column;
}

function resultsOf(
  plans: readonly Planned[],
  findings: readonly EngineFinding[],
  parsed: ReadonlySet<string>,
): LintResult[] {
  const byFile = Map.groupBy(findings, (finding) => finding.file);
  return plans
    .filter(({ file }) => parsed.has(file))
    .map(({ file, rules }) => ({
      filePath: file,
      messages: (byFile.get(file) ?? [])
        .filter(
          (found) => found.rule in rules && conditionsHold(found.rule, found.conditions, file),
        )
        .map((found) => messageOf(found, rules[found.rule]))
        .sort(byPlace),
    }));
}

async function writtenList(
  { root, environment }: EngineLint,
  plans: readonly Planned[],
  { directory, chosen }: { directory: string; chosen: ReadonlySet<string> },
): Promise<string> {
  const list = path.join(directory, 'files.tsv');
  const project = { root, environment };
  const handle = await open(list, 'w');
  try {
    for (const { file, rules } of plans) {
      const cells = [file, file, ...engineSettings({ rules, filename: file, chosen, project })];
      await handle.write(`${cells.join('\t')}\n`);
    }
  } finally {
    await handle.close();
  }
  return list;
}

function lintedFrom(
  out: string,
  plans: readonly Planned[],
  trace: Trace | undefined,
): EngineLinted {
  const findings = readEngineFindings(out);
  traceLines(trace, fallbackLines(findings));
  const files = plans.map(({ file }) => file);
  const parsed = new Set(parsedFiles(files, findings));
  return {
    results: resultsOf(plans, findings, parsed),
    unparsed: findings
      .filter(isParseFailure)
      .map(({ file, message }) => ({ file, reason: message })),
  };
}

async function runPlanned(
  request: EngineLint,
  binary: string,
  plans: readonly Planned[],
): Promise<EngineLinted> {
  const chosen = new Set(plans.flatMap(({ rules }) => Object.keys(rules)));
  const directory = trackTemporaryPath(
    await mkdtemp(path.join(runTemporaryFolder(), 'nitpicker-coding-standards-')),
  );
  try {
    const list = await writtenList(request, plans, { directory, chosen });
    const out = path.join(directory, 'findings.json');
    const rules = [...chosen].map(engineRuleName).sort().join(',');
    const run = await runEngine(
      ['typescript-lint', '--files', list, '--rules', rules, '--out', out].concat(
        traceArguments(request.environment),
      ),
      { binary, cwd: request.root },
    );
    if (run.status === 0) {
      return lintedFrom(out, plans, request.trace);
    }
    noteFailedEngine(STANDARDS_STEP, 'typescript-lint', run);
    return NOTHING_LINTED;
  } finally {
    await rm(directory, { recursive: true, force: true });
    untrackTemporaryPath(directory);
  }
}

export async function lintWithEngine(request: EngineLint): Promise<EngineLinted> {
  const files = [...new Set(request.files.map((file) => path.resolve(request.root, file)))];
  const plans = await Promise.all(files.map((file) => planned(request.eslint, file)));
  assertKnownOptions(
    plans.flatMap(({ rules }) => Object.entries(rules)),
    runsOnEngine,
  );
  const linted = plans.filter(({ rules }) => Object.keys(rules).length > 0);
  if (linted.length === 0) {
    return NOTHING_LINTED;
  }
  const binary = findEngine(request.environment);
  if (binary === undefined) {
    noteMissingEngine(STANDARDS_STEP);
    return NOTHING_LINTED;
  }
  return runPlanned(request, binary, linted);
}
