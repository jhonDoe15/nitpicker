import type { LanguageEntry } from '../../core/languages/language-entry.mts';
import { analyzersOf } from '../../shared/values/analyzers.mts';
import { configuredRunnerAnalyzer } from '../../core/tooling/runner-language/configured-analyzer.mts';
import {
  createGoAnalyzers,
  GO_ANALYZER_NAME,
  GO_MUTATION_ANALYZER_NAME,
} from './adapters/go-analyzer.mts';
import { formatterChoiceFiles } from './adapters/formatting/go-formatters.mts';
import { fixGo } from './fix/go-fix.mts';
import { GO_ANALYZER_COMMAND } from './catalog/go-config.mts';
import { runGoCli } from './adapters/go-runner.mts';
import { describeGoProject } from './init/describe-project.mts';
import { goDoctor } from './doctor/go-doctor.mts';

export const entry: LanguageEntry = {
  doctor: goDoctor,
  analyzers: (config) => analyzersOf(createGoAnalyzers(config.go)),
  configureAnalyzer: (analyzer, config) =>
    configuredRunnerAnalyzer(analyzer, config, {
      names: [GO_ANALYZER_NAME],
      mutationName: GO_MUTATION_ANALYZER_NAME,
      styleFiles: () => formatterChoiceFiles,
    }),
  fix: fixGo,
  describeProject: describeGoProject,
  commands: { [GO_ANALYZER_COMMAND]: runGoCli },
};
