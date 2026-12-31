import path from 'node:path';
import { writtenFile } from '../../../../../../shared/engine/engine-run.mts';
import { MAIN_SOURCE_RULES } from '../pmd-rule-parts.mts';

type RulePlan = {
  readonly reportDir: string;
  readonly mainSources?: readonly string[];
  readonly mainClasspath?: readonly string[];
};

/** Reads the test sources against the classes of the run, which the engine call holds together. */
export const PRIVATE_REFLECTION_RULE = 'ReflectionOnPrivateMemberInTest';
/** Reads how the main sources call what a context test verifies. */
export const UNAWAITED_ASYNC_RULE = 'UnawaitedAsyncVerificationInTest';
/** Reads each test source for git run with the parent environment. */
export const GIT_ENVIRONMENT_RULE = 'GitWithInheritedEnvironmentInTest';
/** Reads the jobs a context test runs, and the settings files beside the sources. */
export const LIVE_JOB_RULE = 'LiveScheduledJobInTest';
export const ENGINE_RUN = 'pmd-engine-run.json';
const XPATH_RULE_KIND = '_XPath';
const EVERY_SOURCE_RULES = [
  PRIVATE_REFLECTION_RULE,
  UNAWAITED_ASYNC_RULE,
  GIT_ENVIRONMENT_RULE,
  LIVE_JOB_RULE,
];

/** The rules of nitpicker that PMD has no counterpart of, so they never run without the engine. */
export const ENGINE_ONLY_RULES: ReadonlySet<string> = new Set([
  ...EVERY_SOURCE_RULES,
  ...MAIN_SOURCE_RULES,
]);

function classpathArguments(reportDir: string, mainClasspath: readonly string[]): string[] {
  return mainClasspath.length === 0
    ? []
    : [
        '--run',
        writtenFile(
          path.join(reportDir, ENGINE_RUN),
          JSON.stringify({ 'main-classpath': mainClasspath }),
        ),
      ];
}

export function engineRuleArguments({
  reportDir,
  mainSources = [],
  mainClasspath = [],
}: RulePlan): string[] {
  const always = [XPATH_RULE_KIND, ...EVERY_SOURCE_RULES];
  return mainSources.length === 0
    ? ['--rules', always.join(',')]
    : [
        ...['--rules', [...always, ...MAIN_SOURCE_RULES].join(',')],
        ...['--main-roots', mainSources.join(path.delimiter)],
        ...classpathArguments(reportDir, mainClasspath),
      ];
}
