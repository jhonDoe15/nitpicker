import type { Environment } from '../../shared/processes/environment.mts';
import { createHash } from 'node:crypto';
import { configError } from '../../shared/config.mts';
import { applyDisable } from './config.mts';
import { CUSTOM_RULES_ANALYZER, RULE_PRESETS } from '../../shared/custom-rules/settings.mts';
import {
  applyCompilerVersion,
  applyCustomRules,
  applyLayout,
  applyLegacyInventory,
  applyTestRunner,
  applyThresholds,
} from './views/analyzer-views.mts';
import { applyAnalyzerTimeouts } from '../../shared/analyzer-timeouts/analyzer-timeouts.mts';
import { languageEntry } from '../languages/language-table.mts';
import { fieldOf, objectOf, textOf } from '../../shared/values/readers.mts';
import type { Analyzer, ProfiledAnalyzer } from '../../shared/values/analyzers.mts';
import type { CustomAnalyzerEntry, NitpickerConfig } from '../../shared/values/config-types.mts';

export type ConfigureContext = {
  readonly headPolicy: unknown;
  readonly environment: Environment;
};

export function configureAnalyzers(
  analyzers: readonly Analyzer[],
  config: NitpickerConfig,
  context: ConfigureContext,
): ProfiledAnalyzer[] {
  return applyAnalyzerTimeouts(
    configuredWithoutTimeouts(analyzers, config, {
      headPolicy: objectOf(context.headPolicy),
      environment: context.environment,
    }),
    config.analyzerTimeoutMinutes,
    [...analyzers, ...(config.analyzers ?? []), ...customRulesName(config)].map(({ name }) => name),
  );
}

function configuredWithoutTimeouts(
  analyzers: readonly Analyzer[],
  config: NitpickerConfig,
  { headPolicy, environment }: { headPolicy: object | undefined; environment: Environment },
): ProfiledAnalyzer[] {
  return applyLegacyInventory(
    addCustomAnalyzers(
      applyLanguageConfig(
        applyCompilerVersion(
          applyTestRunner(
            applyThresholds(
              applyLayout(
                disabledWithCustomRules(analyzers, config, headPolicy),
                headPolicy,
                environment,
              ),
              { thresholds: config.thresholds, headPolicy },
              environment,
            ),
            headPolicy,
          ),
          headPolicy,
          environment,
        ),
        config,
      ),
      { entries: config.analyzers, environment },
    ),
    config.legacyInventory,
  );
}

function customRulesName(config: NitpickerConfig): { name: string }[] {
  return RULE_PRESETS.includes(config.preset) ? [{ name: CUSTOM_RULES_ANALYZER }] : [];
}

function disabledWithCustomRules(
  analyzers: readonly Analyzer[],
  config: NitpickerConfig,
  headPolicy: object | undefined,
): readonly Analyzer[] {
  const configured = withCustomRules(analyzers, config, headPolicy);
  const absent =
    customRulesName(config).length > 0 &&
    !configured.some(({ name }) => name === CUSTOM_RULES_ANALYZER);
  const disable = (config.disable ?? []).filter(
    (name) => !absent || name !== CUSTOM_RULES_ANALYZER,
  );
  return applyDisable(configured, { ...config, disable });
}

function withCustomRules(
  analyzers: readonly Analyzer[],
  config: NitpickerConfig,
  headPolicy: object | undefined,
): readonly Analyzer[] {
  return RULE_PRESETS.includes(config.preset) ? applyCustomRules(analyzers, headPolicy) : analyzers;
}

function applyLanguageConfig(analyzers: readonly Analyzer[], config: NitpickerConfig): Analyzer[] {
  const entry = languageEntry(config.preset);
  return entry === undefined
    ? [...analyzers]
    : analyzers.map((analyzer) => entry.configureAnalyzer(analyzer, config));
}

function createCustomAnalyzer(
  { name, command = '', args = [] }: CustomAnalyzerEntry,
  environment: Environment,
): Analyzer & ProfiledAnalyzer {
  return {
    name,
    version: 'custom',
    custom: true,
    configurationHash: createHash('sha256')
      .update(JSON.stringify({ name, command, args }))
      .digest('hex'),
    exclusions: [],
    createInvocation(context: unknown) {
      const projectRoot = textOf(fieldOf(context, 'projectRoot'));
      const snapshot = fieldOf(context, 'snapshot');
      return {
        command,
        args,
        cwd: projectRoot,
        env: {
          ...environment,
          NITPICKER_ANALYZER: name,
          NITPICKER_PROJECT_ROOT: projectRoot,
          ...(snapshot === undefined ? {} : { NITPICKER_SNAPSHOT: textOf(snapshot) }),
        },
      };
    },
  };
}

function addCustomAnalyzers(
  analyzers: readonly Analyzer[],
  {
    entries = [],
    environment,
  }: {
    readonly entries: readonly CustomAnalyzerEntry[] | undefined;
    readonly environment: Environment;
  },
): Analyzer[] {
  const taken = new Set(analyzers.map(({ name }) => name));
  const custom = entries.map((entry) => {
    if (taken.has(entry.name)) {
      throw configError(`analyzers entry "${entry.name}" clashes with another analyzer name`);
    }
    taken.add(entry.name);
    return createCustomAnalyzer(entry, environment);
  });
  return [...analyzers, ...custom];
}
