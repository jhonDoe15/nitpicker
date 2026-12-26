import path from 'node:path';
import { type EslintOptions, parseArguments } from './eslint/arguments.mts';
import { realpathSync, statSync } from 'node:fs';
import {
  prepareSnapshotDependencies,
  removeSnapshotDependencies,
} from './static-checks/dependencies.mts';
import { type AdapterOutput, writeAdapterFindings } from './typed/output/adapter-output.mts';
import { isInvokedModule } from './typed/output/invoked-module.mts';
import { PACKAGE_ROOT } from '../../../core/tooling/tool-resolution.mts';
import { checkoutModulePath } from '../../../shared/paths/checkout-module.mts';
import {
  linkDependencies,
  installPolicyFiles,
  restorePolicyFiles,
  removeDependencyLinks,
  type DependencyLink,
} from './eslint/policy.mts';
import type { LinkedPolicyFile } from './typed/tooling.mts';
import { validatedContainedFile } from './eslint/paths.mts';
import { detectPackageManager } from './dependency-graph/dependency-install/detect.mts';
import { installedDependencies } from './dependency-graph/installed-dependencies.mts';
import { missingDependenciesMessage } from './dependency-graph/dependency-install/install.mts';
import { runLintEngine } from './lint-engine/lint-engine.mts';
import { engineTrace } from '../../../shared/engine/engine-rows.mts';
import { normalizeEslintResults } from './eslint/normalize.mts';
import { withoutTypedFalsePositives } from './eslint/false-positives/typed/typed-reports.mts';
import { carriedPassNotes, withCarriedTools } from './eslint/carried/carried-reports.mts';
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
  return writeAdapterFindings(
    { failurePrefix: 'ESLint differential adapter failed', args },
    () => runEslint(parseArguments(args, environment)),
    output,
  );
}

if (isInvokedModule(import.meta.url)) {
  process.exitCode = await hostedRun(process.argv.slice(2), process, process.env);
}

export async function runEslint(options: EslintOptions): Promise<EslintFinding[]> {
  const state: EslintState = {
    linkedDependencies: [],
    installedPolicyFiles: [],
    preparedDependencies: undefined,
  };
  try {
    const installedPolicyFiles = prepareEslint(options, state);
    const policyConfig = validatedContainedFile(
      options.policyRoot,
      checkoutConfigPath(options.policyRoot, options.configRelativePath),
      '--config',
    );
    const testEnvironments = testEnvironmentsFor(options);
    const { results, crashes } = await runLintEngine({
      options,
      projectConfigPath: installedPolicyFiles.at(0)?.targetPath,
      policyConfigPath: policyConfig.canonicalPath,
      testEnvironments,
      trace: engineTrace({ ...process.env, ...options.environment }, (line) =>
        process.stderr.write(line),
      ),
    });
    const findings = normalizeEslintResults({
      value: withoutTypedFalsePositives(results, {
        projectRoot: options.projectRoot,
        environment: { ...process.env, ...options.environment },
      }),
      projectRoot: options.projectRoot,
      analyzerName: options.analyzerName,
    });
    const crashNotes = ruleCrashNotes(crashes, options.analyzerName);
    return [
      ...withCarriedTools(findings, options.environment),
      ...testEnvironmentNotices({ testEnvironments, analyzerName: options.analyzerName }),
      ...crashNotes,
      ...carriedPassNotes([...findings, ...crashNotes], options.environment, productionLayout),
    ];
  } finally {
    cleanUpEslint(state);
  }
}

function prepareEslint(options: EslintOptions, state: EslintState): LinkedPolicyFile[] {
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
  const installedPolicyFiles = installPolicyFiles(options);
  state.installedPolicyFiles = installedPolicyFiles;
  return installedPolicyFiles;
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
