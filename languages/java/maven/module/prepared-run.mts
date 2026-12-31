import { usesConfigRetries } from '../../../../shared/conventions/tool-precedence.mts';
import { effectsOptions } from '../../adapters/effects/effects-options.mts';
import { writeSpringRuleset } from '../../adapters/spring/proxies/proxy-ruleset.mts';
import {
  checkstyleIndentation,
  javaFormatterFlags,
  javaFormatterSettings,
} from '../../adapters/style/java-style.mts';
import { formatterVersion } from '../../adapters/style/jvm-formatters.mts';
import { startMavenIndex } from '../../builds/build-index/maven-index.mts';
import { pitHistoryOf } from '../../builds/pit-history/pit-history.mts';
import { writeSpringRoles } from '../../catalog/settings/spring-roles.mts';
import { withMavenEffects } from '../effects/effects-session.mts';
import { startJavaToolHosts } from '../programs/tool-host-program.mts';
import { holdsWholeReactor, missesUsers } from '../reactor/maven-scope.mts';
import type {
  AnalyzeRequest,
  MavenPresetOptions,
  MavenPresetRun,
  MavenRun,
  Prepared,
} from '../typed/maven-build-types.mts';
import type { MavenModule } from '../typed/maven-values.mts';
import type { GuardProject } from '../typed/module-run.mts';
import { analyzeModules } from './maven-module.mts';
import type { JavaEnvironment, JavaPolicy } from '../../adapters/typed/java-values.mts';

type PreparedRequest = {
  readonly environment: JavaEnvironment;
  readonly pitDeadline: number | undefined;
  readonly configs: unknown;
  readonly policy: JavaPolicy;
  readonly work: string;
  readonly warn: MavenPresetOptions['warn'];
};

function guardProject(
  projectRoot: string,
  policy: JavaPolicy,
  modules: readonly MavenModule[],
): GuardProject {
  return {
    projectRoot,
    baselineRoot: policy.snapshot === 'head' ? policy.baselineRoot : undefined,
    reactor: modules.map((module) => module.coordinates),
  };
}

function analyzeAll({ analyzed, policy, kotlin, work, ...shared }: AnalyzeRequest): unknown[] {
  const indentation = checkstyleIndentation(policy.conventions);
  const formatterFlags = javaFormatterFlags(policy.conventions);
  const style = {
    javaStyle: policy.javaStyle,
    indentation,
    formatterFlags,
    formatterVersion: formatterVersion(
      policy.javaStyle,
      shared.pinned,
      javaFormatterSettings(policy.conventions).version,
    ),
  };
  const springRoles = writeSpringRoles(policy['springRoles'], work);
  const springRules = writeSpringRuleset(shared.projectRoot, work);
  return analyzeModules(
    analyzed.map(({ module, classpaths, environment = shared.environment }) => ({
      ...shared,
      environment,
      module,
      classpaths,
      style,
      retriesPass: usesConfigRetries(policy.toolPrecedence),
      pitHistory: pitHistoryOf(policy, shared.projectRoot),
      kotlinOptions: kotlin.options,
      spring: policy['spring'],
      featureFolders: policy['featureFolders'],
      springRoles,
      springRules,
      mutationScope: policy['mutationScope'],
    })),
    shared,
  );
}

export function runPrepared(
  run: MavenRun,
  { modules, scope, kotlin, timedOut, failed, ...prepared }: Prepared,
  { environment, pitDeadline, configs, policy, work, warn }: PreparedRequest,
): MavenPresetRun {
  const { projectRoot } = run;
  const hosts = startJavaToolHosts({
    work,
    modules: modules.length,
    tools: prepared.tools,
    pinned: run.pinned,
    warn: warn ?? { write: () => undefined },
  });
  const engine = { ...run, ...prepared, environment, effectsOptions: effectsOptions(projectRoot) };
  const testsFailures = withMavenEffects(
    engine,
    () =>
      analyzeAll({
        ...engine,
        testsSkipped: timedOut.length > 0,
        pitDeadline,
        configs,
        policy,
        kotlin,
        work,
        project: guardProject(projectRoot, policy, prepared.built),
      }),
    hosts,
  );
  return {
    moduleDirs: modules.map((module) => module.basedir),
    testsFailures: [...testsFailures, ...timedOut],
    formatAdvice: kotlin.options?.advice,
    notAffected: scope.notAffected,
    failedModules: failed,
    ...startMavenIndex({ ...run, ...prepared, checked: modules }, environment),
    complete: holdsWholeReactor({ reactor: prepared.built, checked: modules }),
    unseenModules: missesUsers({ reactor: prepared.built, failed: failed.length, projectRoot }),
  };
}
