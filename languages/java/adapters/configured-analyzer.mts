import { DEFAULT_LEGACY_INVENTORY } from '../../../shared/legacy-inventory.mts';
import type { Analyzer } from '../../../shared/values/analyzers.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';
import { fieldsOf } from '../../../shared/values/readers.mts';
import { configureJavaAnalyzer } from './java-policy.mts';
import { callUntyped } from './typed/java-values.mts';

/** The project files whose content changes a configured analyzer's result. */
export type StyleFiles = (policyRoot: string) => readonly string[];

/** How a language's runner analyzers take the config: which ones, and the style files. */
export type RunnerAnalyzers = {
  readonly names: readonly string[];
  readonly mutationName?: string | undefined;
  readonly styleFiles?: ((analyzerName: string) => StyleFiles | undefined) | undefined;
};

function runnerOptions(
  config: NitpickerConfig,
  analyzerName: string,
  { mutationName, styleFiles }: RunnerAnalyzers,
): object {
  return {
    kotlin: config.kotlin,
    java: config.java,
    mutationOff: (config.disable ?? []).includes('mutation'),
    buildOff: (config.disable ?? []).includes('build'),
    tools: config.tools,
    testConsole: config.testConsole,
    styleFiles: styleFiles?.(analyzerName),
    exclude: config.exclude,
    legacyInventory: config.legacyInventory ?? DEFAULT_LEGACY_INVENTORY,
    ...(analyzerName === mutationName
      ? {
          thresholds: { crapLimit: config.thresholds?.['crapLimit'] },
          exceptions: config.exceptions,
        }
      : {
          thresholds: config.thresholds,
          exceptions: config.exceptions,
          duplicates: config.duplicates,
        }),
  };
}

/** Passes the config to a runner analyzer of the language: its arguments and hash inputs. */
export function configuredRunnerAnalyzer(
  analyzer: Analyzer,
  config: NitpickerConfig,
  runners: RunnerAnalyzers,
): Analyzer {
  const names = [
    ...runners.names,
    ...(runners.mutationName === undefined ? [] : [runners.mutationName]),
  ];
  if (!names.includes(analyzer.name)) {
    return analyzer;
  }
  const options = runnerOptions(config, analyzer.name, runners);
  return { ...analyzer, ...fieldsOf(callUntyped(configureJavaAnalyzer, analyzer, options)) };
}
