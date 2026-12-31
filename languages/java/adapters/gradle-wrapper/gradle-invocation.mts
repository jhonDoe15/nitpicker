import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { javaStyleProperties } from '../style/java-style.mts';
import { toolConfigProperties } from '../tool-config/tool-config-choices.mts';
import { writeSpringRoles } from '../../catalog/settings/spring-roles.mts';
import { writeSpringRuleset } from '../spring/proxies/proxy-ruleset.mts';
import { effectsProperties } from '../effects/effects-options.mts';
import { pitHistoryProperties } from '../../builds/pit-history/pit-history.mts';
import { gradlePitDeadlineMs } from '../../builds/pit-failure/pit-failure.mts';
import { REPORT_OVERHEAD_MS } from './gradle-budget.mts';
import { textOf, textsOf } from '../../../../shared/values/readers.mts';
import { type JavaPolicy } from '../typed/java-values.mts';
import type { JavaBudget } from '../typed/java-run-options.mts';
import type { GradleOptions } from './gradle-process.mts';
import { gradleToolEnvironment } from './memory/gradle-memory.mts';

type RunRequest = {
  readonly initScript: string;
  readonly directory: string;
  readonly policy: JavaPolicy;
  readonly projectRoot: string;
  readonly testsFailedModules?: readonly string[];
  readonly testsSkipped: boolean;
  readonly budget?: JavaBudget | undefined;
};
type JsonFileTarget = { readonly target: string; readonly property: string };
type OptionsRequest = {
  readonly projectRoot: string;
  readonly budget: JavaBudget;
  readonly spawn: GradleOptions['spawn'];
  readonly environment?: Readonly<Record<string, string | undefined>> | undefined;
};

const MAX_OUTPUT_BYTES = 50 * 1024 * 1024;
const MUTATION_SCOPE_FILE = 'mutation-scope.json';
const CHANGED_FILES_FILE = 'changed-files.json';

export function gradleOptions(
  shell: unknown,
  { projectRoot, budget, spawn, environment }: OptionsRequest,
): GradleOptions {
  return {
    cwd: projectRoot,
    encoding: 'utf8',
    maxBuffer: MAX_OUTPUT_BYTES,
    shell,
    timeout: budget.commandTimeoutMs,
    ...(environment === undefined ? {} : { env: gradleToolEnvironment(environment) }),
    spawn,
  };
}

function headFactProperties(projectRoot: string, policy: JavaPolicy, directory: string): string[] {
  mkdirSync(directory, { recursive: true });
  const roles = writeSpringRoles(policy['springRoles'], directory);
  const springRules = writeSpringRuleset(projectRoot, directory);
  return [
    ...javaStyleProperties(policy),
    ...effectsProperties(projectRoot),
    ...(policy['spring'] === true ? ['-Pnitpicker.spring=true'] : []),
    ...(policy['featureFolders'] === true ? ['-Pnitpicker.featureFolders=true'] : []),
    ...(roles === undefined ? [] : [`-Pnitpicker.spring.roles=${textOf(roles)}`]),
    ...(springRules === undefined ? [] : [`-Pnitpicker.pmd.springRules=${textOf(springRules)}`]),
  ];
}

export function jsonFileProperty(value: unknown, { target, property }: JsonFileTarget): string[] {
  if (value === undefined) {
    return [];
  }
  writeFileSync(target, JSON.stringify(value));
  return [`-Pnitpicker.${property}=${target}`];
}

export function pitDeadlineProperties(budget: JavaBudget | undefined): string[] {
  const deadline =
    budget === undefined
      ? Number.POSITIVE_INFINITY
      : Math.floor(gradlePitDeadlineMs(budget, REPORT_OVERHEAD_MS));
  return Number.isFinite(deadline) ? [`-Pnitpicker.pit.deadline=${String(deadline)}`] : [];
}

export function gradleArguments(
  baseArguments: readonly string[],
  {
    projectRoot,
    initScript,
    policy,
    directory,
    testsFailedModules = [],
    testsSkipped,
    budget,
  }: RunRequest,
): string[] {
  const common = [
    ...baseArguments,
    ...(policy.quick === true ? ['-Pnitpicker.quick=true'] : []),
    ...(policy['mutationOff'] === true ? ['-Pnitpicker.mutation=off'] : []),
    ...(policy.analyzeGeneratedSources === true ? ['-Pnitpicker.analyzeGenerated=true'] : []),
    '--build-cache',
  ];
  return [
    ...common,
    ...(testsFailedModules.length > 0
      ? [`-Pnitpicker.testsFailed=${testsFailedModules.join(',')}`]
      : []),
    ...(testsSkipped ? ['-Pnitpicker.testsSkipped=true'] : []),
    ...toolConfigProperties(projectRoot, policy, { directory }),
    ...headFactProperties(projectRoot, policy, directory),
    ...jsonFileProperty(policy['mutationScope'], {
      target: path.join(directory, MUTATION_SCOPE_FILE),
      property: 'mutationScope',
    }),
    ...jsonFileProperty(policy['changedFiles'], {
      target: path.join(directory, CHANGED_FILES_FILE),
      property: 'changedFiles',
    }),
    ...textsOf(pitHistoryProperties(policy, projectRoot)),
    ...pitDeadlineProperties(budget),
    '-I',
    initScript,
    'nitpickerJava',
  ];
}
