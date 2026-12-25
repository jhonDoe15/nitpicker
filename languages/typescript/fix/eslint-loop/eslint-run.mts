import { existsSync, realpathSync } from 'node:fs';
import path from 'node:path';
import type { EslintCheck } from '../../preset/checks/typed/check-types.mts';
import { eslintChecks } from '../../preset/quality-checks.mts';
import {
  PROJECT_LAYER_VARIABLE,
  projectLayerValue,
} from '../../adapters/lint-engine/project-layer.mts';
import type { ToolSettings } from '../../preset/typed/head-policy-types.mts';
import { PACKAGE_ROOT } from '../../../../core/tooling/tool-resolution.mts';
import { checkoutModulePath as untypedCheckoutModulePath } from '../../../../shared/paths/checkout-module.mts';
import type { FixFile, FixSettings } from '../../../../core/fix/typed/fix-types.mts';
import type { LinkedPolicyFile } from '../../adapters/typed/tooling.mts';
import type { Reported } from '../selection/write-planned.mts';
import { reportedFilesOf, type ReportedFile } from '../typed/eslint-report.mts';
import { containedPath } from '../../../../core/fix/tool-steps/paths/contained-path.mts';
import { runFixCommand } from '../../../../core/fix/tool-steps/commands/fix-command.mts';
import type { Layout } from '../typed/fix-views.mts';
import { selectedEslintRules } from '../selection/selected-fixes.mts';
import { SELECTED_RULES_VARIABLE, selectedRulesValue } from '../lint-worker/fix-selection.mts';

const checkoutModulePath: (file: string) => string = untypedCheckoutModulePath;

export type EslintSettings = Pick<
  FixSettings,
  'projectRoot' | 'executeFixCommand' | 'selectedRules' | 'writer'
> & {
  readonly policyEnvironment: NodeJS.ProcessEnv;
  readonly eslintSettings: ToolSettings | undefined;
  readonly layout: Layout;
};
export function eslintCheck(name: string): EslintCheck {
  const found = eslintChecks.find((check) => check.name === name);
  if (found === undefined) {
    throw new Error(`The ${name} check is not defined`);
  }
  return found;
}

export const eslintPolicy = eslintCheck('eslint-lint');
const loggingPolicy = eslintCheck('eslint-logging');

const EXTRA_POLICY_VARIABLE = 'NITPICKER_DIFF_ESLINT_EXTRA_POLICY_CONFIG';

const REPORT_EXCERPT_LENGTH = 200;

function eslintEnvironment(settings: EslintSettings, linked: LinkedPolicyFile): NodeJS.ProcessEnv {
  const { projectRoot, policyEnvironment } = settings;
  return {
    ...policyEnvironment,
    NITPICKER_DIFF_ESLINT_POLICY_CONFIG: checkoutModulePath(
      path.join(PACKAGE_ROOT, eslintPolicy.configRelativePath),
    ),
    NITPICKER_DIFF_ESLINT_PROJECT_ROOT: projectRoot,
    NITPICKER_DIFF_ESLINT_PROJECT_CONFIG: linked.targetPath,
    [EXTRA_POLICY_VARIABLE]: checkoutModulePath(
      path.join(PACKAGE_ROOT, loggingPolicy.configRelativePath),
    ),
    [SELECTED_RULES_VARIABLE]: selectedRulesValue(selectedEslintRules(settings.selectedRules)),
    [PROJECT_LAYER_VARIABLE]: projectLayerValue(settings.eslintSettings, {
      liveProjectRoot: projectRoot,
      addsRules: true,
    }),
  };
}

export type LintPass = {
  readonly files: readonly FixFile[];
  readonly linked: LinkedPolicyFile;
  readonly workerDirectory: string;
};

const CLIENT_SCRIPT = 'languages/typescript/fix/lint-worker/worker-client.mjs';
const WRAPPER_CONFIG = 'languages/typescript/adapters/eslint-wrapper.config.mjs';

function runEslint(settings: EslintSettings, { files, linked, workerDirectory }: LintPass) {
  const { projectRoot, executeFixCommand } = settings;
  return runFixCommand({
    operation: 'eslint-fix',
    command: process.execPath,
    args: [
      checkoutModulePath(path.join(PACKAGE_ROOT, CLIENT_SCRIPT)),
      workerDirectory,
      checkoutModulePath(path.join(PACKAGE_ROOT, WRAPPER_CONFIG)),
      '--',
      ...files.map(({ path: name }) => `./${name}`),
    ],
    cwd: projectRoot,
    acceptedStatuses: [0, 1],
    environment: eslintEnvironment(settings, linked),
    input: undefined,
    executeFixCommand,
  });
}

function namesByPath(projectRoot: string, files: readonly FixFile[]): Map<string, string> {
  return new Map(
    files.flatMap(({ path: name }) => {
      const full = containedPath(projectRoot, name);
      return existsSync(full)
        ? [
            [full, name],
            [realpathSync(full), name],
          ]
        : [[full, name]];
    }),
  );
}

function parseReport(stdout: string): readonly unknown[] {
  let results: unknown;
  try {
    results = JSON.parse(stdout);
  } catch (error) {
    throw new Error('ESLint returned invalid JSON', { cause: error });
  }
  if (!Array.isArray(results)) {
    throw new Error(
      `ESLint returned an unexpected report: ${stdout.slice(-REPORT_EXCERPT_LENGTH)}`,
    );
  }
  return results;
}

function reportedFiles(projectRoot: string, files: readonly FixFile[], stdout: string): Reported[] {
  const names = namesByPath(projectRoot, files);
  return reportedFilesOf(parseReport(stdout)).map(
    ({ filePath, output, messages }: ReportedFile) => {
      const name = names.get(filePath);
      if (name === undefined) {
        throw new Error(`ESLint reported a file it was not given: ${filePath}`);
      }
      return { name, output, messages, fatal: messages.some(({ fatal }) => fatal === true) };
    },
  );
}

export function lintPass(settings: EslintSettings, pass: LintPass): Reported[] {
  return reportedFiles(settings.projectRoot, pass.files, runEslint(settings, pass).stdout);
}
