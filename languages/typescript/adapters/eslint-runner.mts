import path from 'node:path';
import { setImmediate } from 'node:timers/promises';
import { type EslintOptions, parseArguments } from './eslint/arguments.mts';
import { realpathSync, statSync } from 'node:fs';
import {
  prepareSnapshotDependencies,
  removeSnapshotDependencies,
} from './static-checks/dependencies.mts';
import { type AdapterOutput, writeAdapterReport } from './typed/output/adapter-output.mts';
import { isInvokedModule } from './typed/output/invoked-module.mts';
import { PACKAGE_ROOT } from '../../../core/tooling/tool-resolution.mts';
import { checkoutModulePath } from '../../../shared/paths/checkout-module.mts';
import {
  linkDependencies,
  installPolicyFiles,
  policyTargets,
  restorePolicyFiles,
  removeDependencyLinks,
  type DependencyLink,
} from './eslint/policy.mts';
import type { LinkedPolicyFile } from './typed/tooling.mts';
import { validatedContainedFile } from './eslint/paths.mts';
import { detectPackageManager } from './dependency-graph/dependency-install/detect.mts';
import { installedDependencies } from './dependency-graph/installed-dependencies.mts';
import { missingDependenciesMessage } from './dependency-graph/dependency-install/install.mts';
import { type LintEngineRun, runLintEngine, startedLintPlan } from './lint-engine/lint-engine.mts';
import { engineTrace } from '../../../shared/engine/engine-rows.mts';
import { normalizeEslintResults } from './eslint/normalize.mts';
import {
  withTypedAnswers,
  withoutTypedFalsePositives,
} from './eslint/false-positives/typed/typed-reports.mts';
import { carriedPassNotes, withCarriedTools } from './eslint/carried/carried-reports.mts';
import { withCarriedStandards } from './eslint/carried/standards/carried-standards.mts';
import { withCarriedTypecheck } from './eslint/carried/carried-typecheck.mts';
import { productionLayout } from '../preset/eslint-config/typed/policy-views.mts';
import { ruleCrashNotes } from './lint-engine/crashes/rule-crashes.mts';
import type { EslintFinding } from './eslint/typed/engine.mts';
import {
  testEnvironmentNotices,
  testEnvironmentsFor,
} from '../preset/test-environment/resolve-environment.mts';

type EslintState = {
  linkedDependencies: DependencyLink[];
  installedPolicyFiles: LinkedPolicyFile[];
  preparedDependencies: unknown;
};

type PreparedLint = Pick<
  LintEngineRun,
  'policyConfigPath' | 'projectConfigPath' | 'plan' | 'takeBeside'
> & {
  readonly testEnvironments: ReturnType<typeof testEnvironmentsFor>;
};

function checkoutConfigPath(policyRoot: string, relativePath: string): string {
  const packaged = path.resolve(policyRoot, relativePath);
  const source = checkoutModulePath(packaged);
  return source === packaged ? relativePath : path.relative(policyRoot, source);
}

export function hostedRun(
  args: readonly string[],
  output: AdapterOutput,
  environment: NodeJS.ProcessEnv,
): Promise<number> {
  return writeAdapterReport(
    { failurePrefix: 'ESLint differential adapter failed', args },
    async () => {
      const unanswered: string[] = [];
      const findings = await runEslint(parseArguments(args, environment), unanswered);
      return { findings, ...(unanswered.length === 0 ? {} : { unanswered }) };
    },
    output,
  );
}

if (isInvokedModule(import.meta.url)) {
  process.exitCode = await hostedRun(process.argv.slice(2), process, process.env);
}

/**
 * Lints once the dependencies are in place. The plan of the lint starts first, because everything else waits for it:
 * its process only starts once this one lets go, which is why the policy files wait a turn.
 */
export async function runEslint(
  options: EslintOptions,
  unanswered: string[] = [],
): Promise<EslintFinding[]> {
  const state: EslintState = {
    linkedDependencies: [],
    installedPolicyFiles: [],
    preparedDependencies: undefined,
  };
  try {
    prepareDependencies(options, state);
    const prepared = preparedLint(options);
    return await withCarriedStandards(
      { options, inherited: process.env, unanswered },
      (takeBeside) =>
        withCarriedTypecheck({ options, inherited: process.env }, async (carrying) => {
          await setImmediate();
          state.installedPolicyFiles = installPolicyFiles(options);
          return lintFindings(carrying, { ...prepared, takeBeside });
        }),
    );
  } finally {
    cleanUpEslint(state);
  }
}

function preparedLint(options: EslintOptions): PreparedLint {
  const { policyRoot, configRelativePath } = options;
  const lint = {
    policyConfigPath: validatedContainedFile(
      policyRoot,
      checkoutConfigPath(policyRoot, configRelativePath),
      '--config',
    ).canonicalPath,
    projectConfigPath: policyTargets(options).at(0),
    testEnvironments: testEnvironmentsFor(options),
  };
  return { ...lint, plan: startedLintPlan({ options, ...lint }) };
}

async function lintFindings(
  options: EslintOptions,
  prepared: PreparedLint,
): Promise<EslintFinding[]> {
  const { testEnvironments } = prepared;
  const project = {
    projectRoot: options.projectRoot,
    environment: { ...process.env, ...options.environment },
  };
  const { linted, known } = await withTypedAnswers(project, (onFirstReports) =>
    runLintEngine({
      ...prepared,
      options,
      trace: engineTrace(project.environment, (line) => process.stderr.write(line)),
      onFirstReports,
    }),
  );
  const findings = normalizeEslintResults({
    value: withoutTypedFalsePositives(linted.results, { ...project, known }),
    projectRoot: options.projectRoot,
    analyzerName: options.analyzerName,
  });
  const crashNotes = ruleCrashNotes(linted.crashes, options.analyzerName);
  return [
    ...withCarriedTools(findings, options.environment),
    ...testEnvironmentNotices({ testEnvironments, analyzerName: options.analyzerName }),
    ...crashNotes,
    ...carriedPassNotes([...findings, ...crashNotes], options.environment, productionLayout),
  ];
}

function prepareDependencies(options: EslintOptions, state: EslintState): void {
  const installed = installedDependencies(options.liveProjectRoot);
  if (typeof installed !== 'string') {
    const packageManager = detectPackageManager(options.liveProjectRoot);
    throw new Error(
      missingDependenciesMessage(packageManager, path.join(packageManager.root, 'node_modules')),
    );
  }
  const dependencyRoot = realpathSync(installed);
  if (!statSync(dependencyRoot).isDirectory()) {
    throw new Error(`Installed ESLint dependencies are missing at ${dependencyRoot}`);
  }
  state.preparedDependencies = prepareSnapshotDependencies(options);
  if (options.policyRoot !== PACKAGE_ROOT) {
    state.linkedDependencies = linkDependencies({ dependencyRoot, roots: [options.policyRoot] });
  }
}

function cleanUpEslint(state: EslintState): void {
  try {
    restorePolicyFiles(state.installedPolicyFiles);
  } finally {
    try {
      removeDependencyLinks(state.linkedDependencies);
    } finally {
      removeSnapshotDependencies(state.preparedDependencies);
    }
  }
}
