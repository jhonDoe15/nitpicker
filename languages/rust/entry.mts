import path from 'node:path';
import type { LanguageEntry } from '../../core/languages/language-entry.mts';
import { analyzersOf } from '../../shared/values/analyzers.mts';
import { configuredRunnerAnalyzer } from '../../core/tooling/runner-language/configured-analyzer.mts';
import type { ConfigureOptions } from '../../core/tooling/runner-language/configure/configure-types.mts';
import { fieldOf } from '../../shared/values/readers.mts';
import { createRustAnalyzers } from './adapters/rust-analyzer.mts';
import { runRustCli } from './adapters/rust-runner.mts';
import { fixRust } from './fix/rust-fix.mts';
import {
  NESTED_PROJECTS_OPTION,
  RUST_ANALYZER_COMMAND,
  RUST_ANALYZER_NAME,
  RUST_DEPENDENCIES_ANALYZER_NAME,
  RUST_MUTATION_ANALYZER_NAME,
  RUST_TESTS_ANALYZER_NAME,
} from './catalog/rust-config.mts';
import { rustDoctor } from './doctor/rust-doctor.mts';
import { describeRustProject } from './init/describe-project.mts';

const STYLE_FILES = [
  'rustfmt.toml',
  '.rustfmt.toml',
  'clippy.toml',
  '.clippy.toml',
  'rust-toolchain.toml',
  'rust-toolchain',
  '.cargo/config.toml',
  '.cargo/config',
];

function styleFiles(policyRoot: string): string[] {
  return STYLE_FILES.map((file) => path.join(policyRoot, file));
}

function nestedProjectArguments(options: ConfigureOptions): string[] {
  const nested = fieldOf(options, 'nestedProjects');
  return nested === undefined ? [] : [NESTED_PROJECTS_OPTION, JSON.stringify(nested)];
}

export const entry: LanguageEntry = {
  doctor: rustDoctor,
  analyzers: () => analyzersOf(createRustAnalyzers()),
  configureAnalyzer: (analyzer, config) =>
    configuredRunnerAnalyzer(analyzer, config, {
      names: [RUST_ANALYZER_NAME, RUST_TESTS_ANALYZER_NAME, RUST_DEPENDENCIES_ANALYZER_NAME],
      mutationName: RUST_MUTATION_ANALYZER_NAME,
      styleFiles: () => styleFiles,
      languageOptions: ({ nestedProjects }) => ({ nestedProjects }),
      language: { buildArguments: nestedProjectArguments },
    }),
  fix: fixRust,
  describeProject: describeRustProject,
  commands: { [RUST_ANALYZER_COMMAND]: runRustCli },
};
