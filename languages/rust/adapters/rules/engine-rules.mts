import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { engineCrashedOn } from '../../../../shared/engine/notices/crashes/crash-log.mts';
import { isEngineReport } from '../../../../shared/engine/report/engine-report.mts';
import { runEngineSync } from '../../../../shared/engine/engine-run.mts';
import { hash, occurrenceCounter } from '../../../../shared/rules/finding-parts.mts';
import { formatAgnosticText } from '../../../../shared/source-text/format-tokens.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import { RUST_RULES_TOOL } from '../../catalog/rust-config.mts';
import {
  CERTAIN_RESULT,
  CERTAIN_RESULT_IN_TESTS,
  RUST_PRESET_RULE_IDS,
  RUST_REPORT_ONLY_RULE_IDS,
  RUST_TEST_RULE_IDS,
} from '../../catalog/rules/rule-ids.mts';
import { isGeneratedRust, isTestLine } from '../structure/rust-sources.mts';
import { rustBoundaryFindings } from './boundary-rules.mts';
import { rustDepthFindings } from './depth-rules.mts';
import type { FindingRow, RustContext, RustPolicy, RustSource } from '../rust-types.mts';

const RULES_FOLDER = 'rust-rules';
const LINE_REFERENCE = /\d+/gu;
const EXCEPTION_HINT =
  'If the code is right as it is, add an exception with a reason to nitpicker.config.json.';

type Pass = {
  readonly binary: string;
  readonly run: EngineRun;
  readonly options: readonly string[];
};

type EngineFinding = {
  readonly file: string;
  readonly rule: string;
  readonly line: number;
  readonly column: number;
  readonly message: string;
};

export type EngineRun = (
  argumentList: readonly string[],
  options: { readonly binary: string; readonly cwd: string; readonly timeoutMs: number },
) => { readonly status: number | undefined; readonly stderr: string };

function failure(message: string): Error {
  return Object.assign(new Error(message), { rule: 'rust-rules-failed' });
}

function readReport(out: string): unknown {
  if (!existsSync(out)) {
    throw failure('the Rust rules did not run: the engine wrote no report');
  }
  const report = parseJson(readFileSync(out, 'utf8'));
  if (!isEngineReport(report)) {
    throw failure('the Rust rules did not run: the engine report has no schemaVersion');
  }
  const handedBack = listOf(fieldOf(report, 'handBacks'))
    .filter((entry) => !engineCrashedOn(textOf(fieldOf(entry, 'file'))))
    .map((entry) => `${textOf(fieldOf(entry, 'file'))} (${textOf(fieldOf(entry, 'reason'))})`);
  if (handedBack.length > 0) {
    throw failure(`the Rust rules could not check ${handedBack.join(', ')}`);
  }
  return report;
}

function engineFindings(report: unknown): EngineFinding[] {
  return listOf(fieldOf(report, 'findings')).map((found) => ({
    file: textOf(fieldOf(found, 'file')),
    rule: textOf(fieldOf(found, 'rule')),
    line: Number(fieldOf(found, 'line')),
    column: Number(fieldOf(found, 'column')),
    message: textOf(fieldOf(found, 'message')),
  }));
}

function lineText(source: RustSource | undefined, line: number): string {
  const text = source?.text.split(/\r?\n/u)[line - 1] ?? '';
  return formatAgnosticText(text, source?.path ?? '') || text.trim();
}

function rows(
  found: readonly EngineFinding[],
  sources: ReadonlyMap<string, RustSource>,
  { inTests }: { readonly inTests: boolean },
): FindingRow[] {
  const nextOccurrence = occurrenceCounter();
  return found.flatMap(({ file, rule, line, column, message }) => {
    const source = sources.get(file);
    if (source !== undefined && (isTestLine(source, line) !== inTests || isGeneratedRust(source))) {
      return [];
    }
    const subject = hash(`${message.replace(LINE_REFERENCE, '')}\0${lineText(source, line)}`);
    const occurrence = nextOccurrence(JSON.stringify([rule, file, subject]));
    return [
      {
        tool: RUST_RULES_TOOL,
        rule,
        path: file,
        identity: `${subject}:occurrence:${String(occurrence)}`,
        message: `${message} ${EXCEPTION_HINT}`,
        classification: RUST_REPORT_ONLY_RULE_IDS.includes(rule) ? 'descriptive' : 'enforceable',
        location: { line, column },
      },
    ];
  });
}

function defaultRun(
  argumentList: readonly string[],
  options: { readonly binary: string; readonly cwd: string; readonly timeoutMs: number },
): ReturnType<EngineRun> {
  return runEngineSync(argumentList, options);
}

function writtenFileList(
  context: RustContext,
  checked: readonly RustSource[],
  folder: string,
): string {
  const list = path.join(folder, 'files.txt');
  writeFileSync(
    list,
    checked
      .map((source) => `${path.join(context.projectRoot, source.path)}\t${source.path}\n`)
      .join(''),
  );
  return list;
}

function ruleReport(
  context: RustContext,
  checked: readonly RustSource[],
  { binary, run, options }: Pass,
): unknown {
  const folder = path.join(context.targetDirectory, RULES_FOLDER);
  mkdirSync(folder, { recursive: true, mode: 0o700 });
  const list = writtenFileList(context, checked, folder);
  const out = path.join(folder, 'findings.json');
  rmSync(out, { force: true });
  const { status, stderr } = run(['rust', '--files', list, ...options, '--out', out], {
    binary,
    cwd: context.projectRoot,
    timeoutMs: context.timeoutMs,
  });
  if (status !== 0) {
    const why =
      status === undefined
        ? 'the engine did not start or timed out'
        : `exit status ${String(status)}`;
    throw failure(`the Rust rules did not run: ${stderr.trim() || why}`);
  }
  return readReport(out);
}

const TEST_RULE_SUBJECT = /temp_dir\(\)|#\[(?:\w+::)*test\b|\bgit[ "]|\bremove_(?:file|dir)/u;

function holdsTests(source: RustSource): boolean {
  return (source.test || source.testLines.length > 0) && TEST_RULE_SUBJECT.test(source.text);
}

function testFindings(
  context: RustContext,
  sources: readonly RustSource[],
  engine: Omit<Pass, 'options'>,
): EngineFinding[] {
  const tested = sources.filter(holdsTests);
  if (tested.length === 0) {
    return [];
  }
  const options = ['--rules', [...RUST_TEST_RULE_IDS, CERTAIN_RESULT_IN_TESTS].join(',')];
  return engineFindings(ruleReport(context, tested, { ...engine, options }));
}

/**
 * nitpicker's own Rust rules, run by the engine (`rust-rules/<rule>`): on the production sources, and
 * the rules on tests on the test code.
 * Without the engine binary (`NITPICKER_ENGINE=off`, or no build for this platform) they do not run.
 */
export function rustRuleFindings(
  context: RustContext,
  sources: readonly RustSource[],
  { policy = {}, run = defaultRun }: { policy?: RustPolicy; run?: EngineRun },
): FindingRow[] {
  const binary = findEngine(context.environment);
  if (binary === undefined) {
    return [];
  }
  const byPath = new Map(sources.map((source) => [source.path, source]));
  const tested = rows(testFindings(context, sources, { binary, run }), byPath, { inTests: true });
  const checked = sources.filter((source) => !source.test);
  if (checked.length === 0) {
    return tested;
  }
  const production = RUST_PRESET_RULE_IDS.filter((rule) => !RUST_TEST_RULE_IDS.includes(rule));
  const rules = [...production, CERTAIN_RESULT].join(',');
  const options = ['--rules', rules, '--depth', '--imports'];
  const report = ruleReport(context, checked, { binary, run, options });
  return [
    ...rows(engineFindings(report), byPath, { inTests: false }),
    ...rustDepthFindings(report, checked, policy),
    ...rustBoundaryFindings(report, checked, policy),
    ...tested,
  ];
}
