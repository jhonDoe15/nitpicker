import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { analyzerDeadlineMs } from '../../../../shared/analyzer-timeouts/analyzer-timeouts.mts';
import { TOOL_RUN_CEILING_MS } from '../../../../shared/processes/deadlines.mts';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { engineCrashedOn } from '../../../../shared/engine/notices/crashes/crash-log.mts';
import { isEngineReport } from '../../../../shared/engine/report/engine-report.mts';
import { type EngineHooks, runEngineSync } from '../../../../shared/engine/engine-run.mts';
import {
  engineAnswers,
  type EngineQuestion,
} from '../../../../shared/engine/model/engine-answers.mts';
import type { EngineAnswer } from '../../../../shared/engine/model/engine-facts.mts';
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

const LINE_REFERENCE = /\d+/gu;
const EXCEPTION_HINT =
  'If the code is right as it is, add an exception with a reason to nitpicker.config.json.';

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
  return report;
}

/** The files of a report that the engine left unread, without those whose crash is reported already. */
function unreadFiles(report: unknown): ReadonlyMap<string, string> {
  return new Map(
    listOf(fieldOf(report, 'handBacks'))
      .map((entry) => [textOf(fieldOf(entry, 'file')), textOf(fieldOf(entry, 'reason'))] as const)
      .filter(([file]) => !engineCrashedOn(file)),
  );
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

type Read = { readonly report: unknown } | { readonly error: unknown };

function readAnswer(out: string): Read {
  try {
    return { report: readReport(out) };
  } catch (error) {
    return { error };
  }
}

function ruleQuestion(
  context: RustContext,
  checked: readonly RustSource[],
  options: readonly string[],
): EngineQuestion {
  return {
    command: ['rust'],
    argumentsIn: (folder) => ['--files', writtenFileList(context, checked, folder), ...options],
    read: readAnswer,
  };
}

function isRead(value: unknown): value is Read {
  return typeof value === 'object' && value !== null;
}

function answeredReport(answer: EngineAnswer | undefined): unknown {
  const { value, ended } = answer ?? {};
  if (isRead(value)) {
    if ('error' in value) {
      throw value.error;
    }
    return value.report;
  }
  const { status, stderr = '' } = ended ?? {};
  const why =
    status === undefined
      ? 'the engine did not start or timed out'
      : `exit status ${String(status)}`;
  throw failure(`the Rust rules did not run: ${stderr.trim() || why}`);
}

const TEST_RULE_SUBJECT = /temp_dir\(\)|#\[(?:\w+::)*test\b|\bgit[ "]|\bremove_(?:file|dir)/u;

function holdsTests(source: RustSource): boolean {
  return (source.test || source.testLines.length > 0) && TEST_RULE_SUBJECT.test(source.text);
}

/**
 * How the engine is started: in the project. One run answers every check, so without a deadline of
 * its own it gets the ceiling of a tool run, not the time of one check.
 */
export function ruleHooks(context: RustContext, run: EngineRun = runEngineSync): EngineHooks {
  return {
    run: (argumentList, options) => {
      const ran = run(argumentList, {
        ...options,
        cwd: context.projectRoot,
        timeoutMs: analyzerDeadlineMs(context.environment) ?? TOOL_RUN_CEILING_MS,
      });
      return { stdout: '', ...ran };
    },
  };
}

/**
 * nitpicker's own Rust rules, run by the engine (`rust-rules/<rule>`): on the production sources, and
 * the rules on tests on the test code.
 * With `NITPICKER_ENGINE=off` they do not run.
 */
export function rustRuleCheck(
  context: RustContext,
  sources: readonly RustSource[],
  { policy = {}, onUnchecked }: { policy?: RustPolicy; onUnchecked: (error: Error) => void },
): {
  readonly questions: readonly EngineQuestion[];
  readonly findings: (answers: readonly EngineAnswer[]) => FindingRow[];
} {
  if (findEngine(context.environment) === undefined) {
    return { questions: [], findings: () => [] };
  }
  const byPath = new Map(sources.map((source) => [source.path, source]));
  const tested = sources.filter(holdsTests);
  const checked = sources.filter((source) => !source.test);
  const testOptions = ['--rules', [...RUST_TEST_RULE_IDS, CERTAIN_RESULT_IN_TESTS].join(',')];
  const production = RUST_PRESET_RULE_IDS.filter((rule) => !RUST_TEST_RULE_IDS.includes(rule));
  const options = ['--rules', [...production, CERTAIN_RESULT].join(','), '--depth', '--imports'];
  const testQuestions = tested.length === 0 ? [] : [ruleQuestion(context, tested, testOptions)];
  const productionQuestions = checked.length === 0 ? [] : [ruleQuestion(context, checked, options)];
  return {
    questions: [...testQuestions, ...productionQuestions],
    findings: (answers) => {
      const reports = answers.map(answeredReport);
      const unread = new Map(reports.flatMap((report) => [...unreadFiles(report)]));
      if (unread.size > 0) {
        const named = [...unread].map(([file, reason]) => `${file} (${reason})`).join(', ');
        const missed = `could not check ${named}, so rules that judge all files together stayed quiet`;
        onUnchecked(failure(`the Rust rules and function limits ${missed}`));
      }
      const read = (report: unknown): EngineFinding[] =>
        engineFindings(report).filter(({ file }) => !unread.has(file));
      const inTests =
        testQuestions.length === 0 ? [] : rows(read(reports[0]), byPath, { inTests: true });
      if (productionQuestions.length === 0) {
        return inTests;
      }
      const report = reports[testQuestions.length];
      return [
        ...rows(read(report), byPath, { inTests: false }),
        ...rustDepthFindings(report, checked, policy),
        ...rustBoundaryFindings(report, checked, policy),
        ...inTests,
      ];
    },
  };
}

/** `rustRuleCheck` in a run of the engine of its own. */
export function rustRuleFindings(
  context: RustContext,
  sources: readonly RustSource[],
  {
    policy = {},
    run,
    onUnchecked = (error) => {
      throw error;
    },
  }: { policy?: RustPolicy; run?: EngineRun; onUnchecked?: (error: Error) => void },
): FindingRow[] {
  const check = rustRuleCheck(context, sources, { policy, onUnchecked });
  return check.findings(
    engineAnswers(check.questions, context.environment, ruleHooks(context, run)),
  );
}
