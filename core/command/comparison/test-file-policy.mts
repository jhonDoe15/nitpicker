import { presetAnalyzers } from '../../configuration/preset-analyzers.mts';
import { configureAnalyzers } from '../../configuration/configure-analyzers.mts';
import { resolveProjectHeadPolicy } from '../../conventions/project-head-policy.mts';
import { requestedAnalyzers } from './analyzers.mts';
import type { Analyzer, ProfiledAnalyzer } from '../../../shared/values/analyzers.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';
import type { ConfiguredCli } from './run-context.mts';
import { selectAnalyzers } from '../../diff/execution/run-analyzers.mts';
import { withSelectedJavaAnalyzer } from '../../../shared/custom-rules/rule-files.mts';
import { fieldsOf } from '../../../shared/values/readers.mts';
import { typescriptRuntime } from '../../languages/typescript-runtime.mts';

type ConfiguredProject = {
  readonly config: NitpickerConfig;
  readonly currentProjectRoot: string;
};

type TestFilePolicy = {
  readonly presetSet: readonly Analyzer[];
  readonly headPolicy: unknown;
  readonly analyzers: readonly ProfiledAnalyzer[];
};

export function configuredWithTestFiles(
  cli: ConfiguredCli,
  { config, currentProjectRoot }: ConfiguredProject,
): TestFilePolicy {
  const { options } = cli;
  const { environment } = cli;
  const presetSet = presetAnalyzers(
    config,
    options.all ? cli.snapshotAnalyzers : cli.analyzers,
    environment,
  );
  const detectedPolicy = resolveProjectHeadPolicy(config, currentProjectRoot, {
    quick: options.quick,
    maven: cli.environment['NITPICKER_MAVEN'],
  });
  const configured = configureAnalyzers(presetSet, config, {
    headPolicy: detectedPolicy,
    environment,
  });
  const headPolicy = withSelectedJavaAnalyzer(
    typescriptRuntime.withProjectTestFiles(fieldsOf(detectedPolicy), {
      projectRoot: currentProjectRoot,
      liveProjectRoot: currentProjectRoot,
      analyzers: requestedAnalyzers(options, configured),
    }),
    selectAnalyzers(configured, options.analyzerNames).map(({ name }) => name),
  );
  return {
    presetSet,
    headPolicy,
    analyzers: configureAnalyzers(presetSet, config, { headPolicy, environment }),
  };
}
