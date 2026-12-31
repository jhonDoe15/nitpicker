import path from 'node:path';
import { engineEnvironment } from '../../../../../shared/engine/engine-environment.config.mts';
import { engineStepLines } from '../../../../../shared/engine/engine-files.mts';
import { readEngineLinesSync } from '../../../../../shared/engine/engine-rows.mts';
import type { NoticeStep } from '../../../../../shared/engine/notices/engine-notices.mts';
import { engineCrashedOn } from '../../../../../shared/engine/notices/crashes/crash-log.mts';
import {
  isUnanswered,
  noteEngineFailure,
} from '../../../../../shared/engine/notices/notice-scope.mts';
import type { ConditionRow } from '../../../../../shared/rules/conditions/condition-rows.mts';
import { baselinePathsOf } from '../../../../../shared/rules/facts/baseline.mts';
import {
  noteReportFailure,
  requireReport,
  type ReportLine,
} from '../../../../../shared/rules/near-duplicates/report/engine-report.mts';
import { uniqueFindings } from '../../../../../shared/rules/reuse/reuse-finding.mts';
import { once } from '../../../../../shared/values/caching/memoized.mts';
import type { Finding } from '../../../../../shared/values/findings.mts';
import { pathInside } from '../../review-rules/java-sources.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import type { JavaPolicy } from '../../typed/java-values.mts';
import type { ReuseUsage } from '../jvm-reuse-types.mts';
import { kotlinFunctions } from '../kotlin/kotlin-functions.mts';
import {
  functionFindings,
  JVM_FUNCTION_RULES,
  type FunctionCheck,
  type FunctionName,
  type FunctionRows,
} from './function-findings.mts';

export type ListedSource = { readonly file: string; readonly module: string };

type Baseline = { readonly root: string; readonly movesFile?: unknown };
type Request = {
  readonly files: readonly ListedSource[];
  readonly packages: readonly { readonly root: string }[];
  readonly exceptions: unknown;
  readonly baseline: Baseline | undefined;
};

/** What the engine finds in the Java and Kotlin files, and what the rules about shared code need of them. */
export type EngineReuse = Pick<ReuseUsage, 'modules' | 'imports'> & {
  readonly findings: readonly Finding[];
};
type Unread = { readonly file: string; readonly reason: string };
type Answer = EngineReuse &
  FunctionCheck & {
    readonly unread: readonly string[];
    readonly unreadFunctions: readonly Unread[];
  };
type Line =
  | Answer
  | FunctionName
  | { readonly nearDuplicate: ReportLine }
  | { readonly condition: ConditionRow }
  | { readonly command?: string };

const COMMAND = 'java-reuse-rules';
const TOOL = 'structure';
const DEFINITION_RULES = ['duplicate-definition', 'exported-name-collision', 'sibling-copy-edit'];
const USAGE_RULES = ['shared-used-by-one-feature', 'public-alternative-bypass'];
const FILE_RULES = [...DEFINITION_RULES, ...USAGE_RULES];

function stepOf(step: string, what: string, rules: readonly string[]): NoticeStep {
  return {
    step,
    tool: TOOL,
    label: 'another reader',
    unchecked: `The rules about ${what} in Java and Kotlin (${rules.join(', ')})`,
    advice: 'Install or fix the engine to check them.',
  };
}

const STEP = stepOf(COMMAND, 'reuse', [...DEFINITION_RULES, ...JVM_FUNCTION_RULES, ...USAGE_RULES]);
const DEFINITIONS = stepOf('java-reuse-definitions', 'repeated and shared code', FILE_RULES);
const FUNCTIONS = stepOf('java-reuse-functions', 'what functions do', JVM_FUNCTION_RULES);
export const NOTHING_REUSED: EngineReuse = { findings: [], modules: [], imports: [] };

const parseLine: (text: string) => Line = JSON.parse;

/** The project before the change as the engine takes it, when the run compares with it. */
export function engineBaselineOf({
  baseline,
  baselineRoot,
  baselineMovesFile,
}: JavaPolicy): { root: string; moved: Record<string, string> } | undefined {
  return fieldOf(baseline, 'snapshot') === 'head' && baselineRoot !== undefined
    ? movedBaseline({ root: baselineRoot, movesFile: baselineMovesFile })
    : undefined;
}

function movedBaseline({ root, movesFile }: Baseline) {
  const moved = baselinePathsOf({ snapshot: 'head', baselineMovesFile: movesFile });
  return { root: path.resolve(root), moved: Object.fromEntries(moved) };
}

function rowsOf(lines: readonly Line[]): FunctionRows {
  return {
    nearDuplicates: lines.flatMap((line) => ('nearDuplicate' in line ? [line.nearDuplicate] : [])),
    names: lines.filter((line) => 'function' in line),
    conditions: lines.flatMap((line) => ('condition' in line ? [line.condition] : [])),
  };
}

function lastOf(lines: readonly Line[]): Answer {
  const last = lines.at(-1);
  if (last === undefined || !('unreadFunctions' in last)) {
    throw new Error(`the answer of ${COMMAND} has no last line`);
  }
  return last;
}

function noteUnread(step: NoticeStep, unread: readonly Unread[]): void {
  const unsaid = unread.filter(({ file }) => !engineCrashedOn(file));
  if (unsaid.length > 0) {
    const files = unsaid.map(({ file, reason }) => (reason === '' ? file : `${file} (${reason})`));
    noteEngineFailure(step, `the engine could not read ${files.join(', ')}`);
  }
}

type Read = { readonly reuse: EngineReuse; readonly nearDuplicateFailures: readonly string[] };

function readAnswer(out: string): Read {
  const lines = [...readEngineLinesSync(out, parseLine)];
  const answer = lastOf(lines);
  noteUnread(
    DEFINITIONS,
    [...new Set(answer.unread)].map((file) => ({ file, reason: '' })),
  );
  noteUnread(FUNCTIONS, answer.unreadFunctions);
  const ofDefinitions = answer.findings.map((finding) => ({ ...finding, tool: TOOL }));
  const ofFunctions = uniqueFindings(functionFindings(rowsOf(lines), answer, TOOL));
  const findings = uniqueFindings([...ofDefinitions, ...ofFunctions]);
  const { modules, imports, nearDuplicateFailures } = answer;
  const isWhole = answer.unread.length === 0;
  const reuse = isWhole ? { findings, modules, imports } : { ...NOTHING_REUSED, findings };
  return { reuse, nearDuplicateFailures };
}

function withFunctions(source: string, functions: string | undefined): string {
  return functions === undefined ? source : `${source.slice(0, -1)},"functions":${functions}}`;
}

/**
 * Asks the engine's `java-reuse-rules` command about the Java and Kotlin files. The result is undefined, with a
 * notice for the report, when the engine is off or fails.
 */
export function engineReuse(
  projectRoot: string,
  { files, packages, exceptions, baseline }: Request,
): EngineReuse | undefined {
  if (files.length === 0) {
    return NOTHING_REUSED;
  }
  const request = {
    exceptions,
    packages: packages.map(({ root }) => ({ root })),
    ...(baseline === undefined ? {} : { baseline: movedBaseline(baseline) }),
  };
  const names = files.map(({ file }) => file);
  const functions = once(() => kotlinFunctions(projectRoot, names));
  function sourceLine({ file, module }: ListedSource): string {
    const source = { path: pathInside(projectRoot, file), display: file, module };
    return withFunctions(JSON.stringify(source), functions().get(file));
  }
  const lines = [() => JSON.stringify(request), ...files.map((file) => () => sourceLine(file))];
  const answer = engineStepLines(
    COMMAND,
    { lines, lineOf: (line) => line(), environment: engineEnvironment(), step: STEP },
    readAnswer,
  );
  if (answer === undefined || isUnanswered(answer)) {
    requireReport(`${COMMAND} gave no answer`);
    return undefined;
  }
  return reported(answer);
}

function reported({ reuse, nearDuplicateFailures }: Read): EngineReuse {
  for (const reason of nearDuplicateFailures) {
    noteReportFailure(reason);
  }
  return reuse;
}

/** What `java-reuse-rules` answered in the file `out`, with its notices. */
export function answeredReuse(out: string): EngineReuse {
  return reported(readAnswer(out));
}
