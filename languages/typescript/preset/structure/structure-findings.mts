import { sharedFactFindings } from '../../../../shared/rules/facts/evaluate.mts';
import { scriptCheckFindings } from '../../../../shared/engine-checks/project-checks/script-checks.mts';
import { serverActionFindings } from '../../../../shared/engine-checks/project-checks/server-actions/server-actions.mts';
import { statedValueFindings } from '../../../../shared/engine-checks/stated-values/stated-values.mts';
import { withFrozenProject } from '../../../../shared/project-files/scope/frozen-checks.mts';
import { uniqueFindings } from '../../../../shared/rules/reuse/reuse-finding.mts';
import type { Finding } from '../../../../shared/values/findings.mts';
import { engineFindings } from '../../adapters/typed/engine-report/engine-report.mts';
import { readHeadPolicy, readLayout } from '../head-policy.mts';
import { engineFunctions } from './engine/engine-functions.mts';
import { isReuseProductionPath } from './reuse/reuse-paths.mts';

const FUNCTION_RULES = ['near-duplicate', 'duplicate-branch', 'result-slip'];
const STEP = {
  step: 'typescript-structure',
  tool: 'structure',
  label: 'the JavaScript structure analyzer',
  unchecked:
    'The size limits, the checks across all modules of the project and those that need its types',
};

export type StructureRequest = {
  readonly projectRoot: string;
  readonly liveProjectRoot?: string | undefined;
  readonly analyzerName: string;
  /** The side of a change that is checked. Only the head is compared with the project before it. */
  readonly snapshot?: 'base' | 'head' | undefined;
  readonly baselineRoot?: string | undefined;
  readonly baselinePaths?: ReadonlyMap<string, string> | undefined;
  /** What the checks that need the project's types are told, null when they are off. */
  readonly typed?: Readonly<Record<string, unknown>> | null;
};

type FunctionRequest = Pick<StructureRequest, 'projectRoot' | 'analyzerName'> & {
  readonly files: readonly string[];
  readonly environment: NodeJS.ProcessEnv;
  readonly exceptions: readonly unknown[] | undefined;
};

function projectFindings(
  {
    projectRoot,
    liveProjectRoot = projectRoot,
    analyzerName,
    snapshot,
    baselineRoot,
    baselinePaths = new Map(),
    typed = null,
  }: StructureRequest,
  environment: NodeJS.ProcessEnv,
): readonly Finding[] {
  const baseline = {
    root: snapshot === 'base' ? undefined : baselineRoot,
    moved: Object.fromEntries(baselinePaths),
  };
  return engineFindings(
    {
      runner: 'structure',
      analyzerName,
      projectRoot,
      liveProjectRoot,
      readsLiveProject: true,
      environment,
      facts: () => ({ baseline, typed }),
    },
    STEP,
  );
}

function functionFindings({
  files,
  exceptions,
  projectRoot,
  analyzerName,
  environment,
}: FunctionRequest): Finding[] {
  const { units, nearDuplicates } = engineFunctions(files, { projectRoot, environment });
  return sharedFactFindings(
    { nearDuplicateUnits: units },
    {
      language: 'typescript',
      analyzerName,
      policy: { exceptions },
      rules: FUNCTION_RULES,
      nearDuplicates,
      withoutEngine: 'notice',
    },
  );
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
    return [
      ...projectFindings(request, environment),
      ...uniqueFindings([
        ...functionFindings(sources),
        ...statedValueFindings(sources),
        ...scriptCheckFindings(sources),
        ...serverActionFindings(sources),
      ]),
    ];
  });
}
