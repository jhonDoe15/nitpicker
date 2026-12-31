import path from 'node:path';
import { engineEnvironment } from '../../../../../shared/engine/engine-environment.config.mts';
import { engineStepLines } from '../../../../../shared/engine/engine-files.mts';
import { readEngineLinesSync } from '../../../../../shared/engine/engine-rows.mts';
import { engineCrashedOn } from '../../../../../shared/engine/notices/crashes/crash-log.mts';
import {
  isUnanswered,
  noteEngineFailure,
} from '../../../../../shared/engine/notices/notice-scope.mts';
import { baselinePathsOf } from '../../../../../shared/rules/facts/baseline.mts';
import type { Finding } from '../../../../../shared/values/findings.mts';
import type { Unit } from '../../near-duplicates/jvm-types.mts';
import { pathInside } from '../../review-rules/java-sources.mts';
import type { ReuseUsage } from '../jvm-reuse-types.mts';

type EngineUnit = Omit<Unit, 'imports'>;
export type ListedSource = { readonly file: string; readonly module: string };

type Baseline = { readonly root: string; readonly movesFile?: unknown };
type Request = {
  readonly files: readonly ListedSource[];
  readonly packages: readonly { readonly root: string }[];
  readonly exceptions: unknown;
  readonly baseline: Baseline | undefined;
};
type Answer = Pick<ReuseUsage, 'modules' | 'imports'> & {
  readonly findings: readonly Finding[];
  readonly testCode: readonly string[];
  readonly unread: readonly string[];
};
type UnitLine = { readonly path: string; readonly nearDuplicateUnits: readonly EngineUnit[] };
type Line = Answer | UnitLine | { readonly command?: string };

/** What the engine finds in the Java and Kotlin files, with the near-duplicate units of each Java file it reads. */
export type EngineReuse = Answer & {
  readonly units: ReadonlyMap<string, readonly EngineUnit[]>;
};

const COMMAND = 'java-reuse-rules';
const TOOL = 'structure';
export const UNIT_RULES = [
  'near-duplicate',
  'decided-condition',
  'duplicate-branch',
  'result-slip',
  'integer-slip',
  'shorter-condition',
];
export const SHARED_USAGE_RULES = ['shared-used-by-one-feature'];
const RULES = [
  'duplicate-definition',
  'exported-name-collision',
  'sibling-copy-edit',
  ...UNIT_RULES,
  ...SHARED_USAGE_RULES,
  'public-alternative-bypass',
];
const STEP = {
  step: COMMAND,
  tool: TOOL,
  label: 'another reader',
  unchecked: `The rules about reuse in Java and Kotlin (${RULES.join(', ')})`,
  advice: 'Install or fix the engine to check them.',
};
const NOTHING: Answer = { findings: [], modules: [], imports: [], testCode: [], unread: [] };

const parseLine: (text: string) => Line = JSON.parse;

function baselineOf({ root, movesFile }: Baseline) {
  const moved = baselinePathsOf({ snapshot: 'head', baselineMovesFile: movesFile });
  return { root: path.resolve(root), moved: Object.fromEntries(moved) };
}

function readAnswer(out: string): EngineReuse {
  let answer: Answer | undefined;
  const units = new Map<string, readonly EngineUnit[]>();
  for (const line of readEngineLinesSync(out, parseLine)) {
    if ('nearDuplicateUnits' in line) {
      units.set(line.path, line.nearDuplicateUnits);
    } else if ('unread' in line) {
      answer = line;
    }
  }
  if (answer === undefined) {
    throw new Error(`the answer of ${COMMAND} has no findings`);
  }
  const findings = answer.findings.map((finding) => ({ ...finding, tool: TOOL }));
  return { ...answer, findings, units };
}

/** Without a file that nobody read, code it shares would look as if fewer files used it. */
function withoutUnread(answer: EngineReuse): EngineReuse {
  if (answer.unread.length === 0) {
    return answer;
  }
  const unsaid = answer.unread.filter((file) => !engineCrashedOn(file));
  if (unsaid.length > 0) {
    noteEngineFailure(STEP, `the engine could not read ${unsaid.join(', ')}`);
  }
  return { ...answer, modules: [], imports: [] };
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
    return { ...NOTHING, units: new Map() };
  }
  const request = {
    exceptions,
    packages: packages.map(({ root }) => ({ root })),
    ...(baseline === undefined ? {} : { baseline: baselineOf(baseline) }),
  };
  const sources = files.map(({ file, module }) => ({
    path: pathInside(projectRoot, file),
    display: file,
    module,
  }));
  const lines = [request, ...sources];
  const answer = engineStepLines(
    COMMAND,
    { lines, environment: engineEnvironment(), step: STEP },
    readAnswer,
  );
  return answer === undefined || isUnanswered(answer) ? undefined : withoutUnread(answer);
}
