import { sharedFactFindings } from '../../../../shared/rules/facts/evaluate.mts';
import { exceptionMatcher } from '../../../../shared/rules/exceptions.mts';
import { RULE_IDS } from '../../../../shared/policy.mts';
import {
  projectCheckFindings,
  type ProjectCheck,
  type ProjectCheckRequest,
} from '../../../../shared/engine-checks/project-checks/engine-rule-findings.mts';
import { scriptChecks } from '../../../../shared/engine-checks/project-checks/script-checks.mts';
import { serverActionCheck } from '../../../../shared/engine-checks/project-checks/server-actions/server-actions.mts';
import { statedValueCheck } from '../../../../shared/engine-checks/stated-values/stated-values.mts';
import { noteNoEngine, structureEngine } from '../../../../shared/engine/engine-files.mts';
import { NOT_FOUND } from '../../../../shared/engine/engine-run.mts';
import type { EngineQuestion } from '../../../../shared/engine/model/engine-answers.mts';
import type { NoticeStep } from '../../../../shared/engine/notices/engine-notices.mts';
import { noteFailedEngine } from '../../../../shared/engine/notices/notice-scope.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import { withFrozenProject } from '../../../../shared/project-files/scope/frozen-checks.mts';
import { uniqueFindings } from '../../../../shared/rules/reuse/reuse-finding.mts';
import type { Finding } from '../../../../shared/values/findings.mts';
import {
  reportedFindings,
  runnerQuestion,
} from '../../adapters/typed/engine-report/engine-report.mts';
import { readHeadPolicy, readLayout } from '../head-policy.mts';
import { FUNCTIONS_STEP, functionsIn, functionsQuestion } from './engine/engine-functions.mts';
import { isReuseProductionPath } from './reuse/reuse-paths.mts';

const FUNCTION_RULES = ['near-duplicate', 'duplicate-branch', 'result-slip'];
const STEP = {
  step: 'typescript-structure',
  tool: 'structure',
  label: 'the JavaScript structure analyzer',
  unchecked:
    'The size limits, the checks across all modules of the project and those that need its types',
};

type StructureCheck = {
  readonly step: NoticeStep;
  readonly question: EngineQuestion;
  readonly findingsIn: (answer: unknown) => readonly Finding[];
};

export type StructureRequest = {
  readonly projectRoot: string;
  readonly liveProjectRoot?: string | undefined;
  readonly analyzerName: string;
  /** The side of a change that is checked. Only the head is compared with the project before it. */
  readonly snapshot?: 'base' | 'head' | undefined;
  readonly baselineRoot?: string | undefined;
  readonly baselinePaths?: ReadonlyMap<string, string> | undefined;
  /** What the checks that need the project's types are told, absent when they are off. */
  readonly typed?: Readonly<Record<string, unknown>> | undefined;
};

function switchedCheck(environment: Environment, check: StructureCheck): ProjectCheck {
  const engine = structureEngine(environment);
  if ('missing' in engine) {
    return {
      questions: [],
      findings: () => {
        noteNoEngine(check.step, engine);
        return [];
      },
    };
  }
  return {
    questions: [check.question],
    findings: ([answer = { ended: NOT_FOUND }]) => {
      if (answer.value !== undefined) {
        return check.findingsIn(answer.value);
      }
      noteFailedEngine(check.step, check.question.command.join(' '), answer.ended);
      return [];
    },
  };
}

function runnerCheck(
  {
    projectRoot,
    liveProjectRoot = projectRoot,
    analyzerName,
    snapshot,
    baselineRoot,
    baselinePaths = new Map(),
    typed,
  }: StructureRequest,
  environment: NodeJS.ProcessEnv,
): ProjectCheck {
  const baseline = {
    root: snapshot === 'base' ? undefined : baselineRoot,
    moved: Object.fromEntries(baselinePaths),
  };
  const question = runnerQuestion({
    runner: 'structure',
    analyzerName,
    projectRoot,
    liveProjectRoot,
    liveListing: 'wanted',
    environment,
    facts: () => ({ baseline, typed }),
  });
  return switchedCheck(environment, { step: STEP, question, findingsIn: reportedFindings });
}

function functionsCheck(request: ProjectCheckRequest): ProjectCheck {
  const { exceptions, analyzerName, environment } = request;
  const isExcepted = exceptionMatcher(exceptions);
  return switchedCheck(environment, {
    step: FUNCTIONS_STEP,
    question: functionsQuestion(
      request,
      request.files.filter((file) => isExcepted(RULE_IDS.nearDuplicate, file)),
    ),
    findingsIn: (answer) => {
      const { units, nearDuplicates, reported } = functionsIn(answer, environment);
      return sharedFactFindings(
        { nearDuplicateUnits: units },
        {
          language: 'typescript',
          analyzerName,
          policy: { exceptions },
          rules: FUNCTION_RULES,
          nearDuplicates,
          reportedNearDuplicates: reported,
          withoutEngine: 'notice',
        },
      );
    },
  });
}

/** The findings of the structure check. */
export function structureFindings(
  request: StructureRequest,
  environment: NodeJS.ProcessEnv,
): Finding[] {
  const { projectRoot, analyzerName } = request;
  const { exceptions, rules } = readHeadPolicy(environment);
  const layout = readLayout(environment);
  return withFrozenProject(() => {
    const files = layout
      .projectCodeFiles(projectRoot, layout.sourceRoots)
      .filter((file) => layout.isSourceFile(file) && isReuseProductionPath(file));
    const sources = { projectRoot, files, environment, analyzerName, exceptions, rules };
    const [found = [], ...others] = projectCheckFindings(environment, [
      runnerCheck(request, environment),
      functionsCheck(sources),
      statedValueCheck(sources),
      ...scriptChecks(sources),
      serverActionCheck(sources),
    ]);
    return [...found, ...uniqueFindings(others.flat())];
  });
}
