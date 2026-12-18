import { configureAll, presetAnalyzers } from '../../configuration/preset-analyzers.mts';
import { resolveProjectHeadPolicy } from '../../conventions/project-head-policy.mts';
import { requestedAnalyzers } from './analyzers.mts';
import { withProjectTestFiles } from '../../../languages/typescript/preset/test-runner/test-files/project-test-files.mts';
import type { Analyzer, ProfiledAnalyzer } from '../../../shared/values/analyzers.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';
import type { ConfiguredCli } from './run-context.mts';
import { selectAnalyzers } from '../../diff/execution/run-analyzers.mts';
import { withSelectedJavaAnalyzer } from '../../../shared/custom-rules/rule-files.mts';
import { fieldsOf } from '../../../shared/values/readers.mts';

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
    maven: cli.environment['NITPICKER_MAVEN'],
  });
  const configured = configureAll(presetSet, config, { headPolicy: detectedPolicy, environment });
  const headPolicy = withSelectedJavaAnalyzer(
    withProjectTestFiles(fieldsOf(detectedPolicy), {
      projectRoot: currentProjectRoot,
      liveProjectRoot: currentProjectRoot,
      analyzers: requestedAnalyzers(options, configured),
    }),
    selectAnalyzers(configured, options.analyzerNames).map(({ name }) => name),
  );
  return {
    presetSet,
    headPolicy,
    analyzers: configureAll(presetSet, config, { headPolicy, environment }),
  };
}
