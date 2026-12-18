import { fileURLToPath } from 'node:url';
import {
  type Analyzer,
  type ProfiledAnalyzer,
  analyzersOf,
} from '../../shared/values/analyzers.mts';
import type { NitpickerConfig, ProjectOverlay } from '../../shared/values/config-types.mts';
import { configureAnalyzers } from './configure-analyzers.mts';
import { createHistoryAnalyzers } from '../../shared/history/analyzers.mts';
import { createHygieneAnalyzers } from '../../shared/hygiene/analyzers.mts';
import { languageEntry } from '../languages/language-table.mts';
import {
  configuredAnalyzers,
  javascriptAnalyzers,
} from '../../languages/typescript/preset/diff/configured-analyzers.mts';
import type { Environment } from '../../shared/processes/environment.mts';
import { checkoutModuleUrl } from '../../shared/paths/checkout-module.mts';

export const configureAll: (
  ...request: Parameters<typeof configureAnalyzers>
) => readonly ProfiledAnalyzer[] = configureAnalyzers;

const entryPath = fileURLToPath(checkoutModuleUrl(new URL('../bin.mjs', import.meta.url)));
const hygieneAnalyzers = analyzersOf(createHygieneAnalyzers(entryPath));
const historyAnalyzers = analyzersOf(createHistoryAnalyzers(entryPath));

export function presetAnalyzers(
  config: NitpickerConfig,
  injected: readonly Analyzer[] | undefined,
  environment: Environment,
): readonly Analyzer[] {
  if (injected !== undefined) {
    return injected;
  }
  const language = languageAnalyzers(config, environment);
  return [...language, ...hygieneAnalyzers, ...optInAnalyzers(config, language)];
}

const repositoryCheckNames = new Set(hygieneAnalyzers.map(({ name }) => name));

export function withRepositoryChecks<T extends { readonly name: string }>(
  analyzers: readonly T[],
  overlay: ProjectOverlay | undefined,
): readonly T[] {
  return overlay?.repositoryChecks === false
    ? analyzers.filter(({ name }) => !repositoryCheckNames.has(name))
    : analyzers;
}

function languageAnalyzers(config: NitpickerConfig, environment: Environment): readonly Analyzer[] {
  const entry = languageEntry(config.preset);
  if (entry !== undefined) {
    return entry.analyzers(config);
  }
  return analyzersOf(
    config.preset === 'javascript'
      ? javascriptAnalyzers(environment)
      : configuredAnalyzers(environment),
  );
}

function optInAnalyzers(config: NitpickerConfig, language: readonly Analyzer[]): Analyzer[] {
  const publishers = language
    .filter(({ publishesModuleImports }) => publishesModuleImports === true)
    .map(({ name }) => name);
  return config.history?.coChange === true
    ? historyAnalyzers.map((analyzer) => ({ ...analyzer, colocatedWith: publishers }))
    : [];
}
