import type { LanguageEntry } from '../../core/languages/language-entry.mts';
import type { FixSettings } from '../../core/fix/typed/fix-types.mts';
import type { NitpickerConfig } from '../../shared/values/config-types.mts';
import { analyzersOf } from '../../shared/values/analyzers.mts';
import { isPlainObject } from '../../shared/values/readers.mts';
import { configuredRunnerAnalyzer } from '../../core/tooling/runner-language/configured-analyzer.mts';
import {
  createPythonAnalyzers,
  MUTATION_ANALYZER_NAME,
  PYTHON_ANALYZER_NAME,
} from './adapters/python-analyzer.mts';
import { mutationConfigFiles, pythonConfigFiles } from './adapters/project-tools/config-files.mts';
import { fixPython } from './fix/python-fix.mts';
import type { PythonFixSettings } from './fix/typed/python-fix-types.mts';
import { PYTHON_RECIPES } from './fix/recipes/python-recipes.mts';
import { describePythonProject } from './init/describe-project.mts';
import { MEASURED_PYTHON_CONVENTIONS } from './conventions/measured-conventions.mts';
import { pythonStyle } from './conventions/python-style.mts';
import { pythonNotices } from './adapters/notices/python-notices.mts';
import { pythonDoctor } from './doctor/python-doctor.mts';

/** The fix settings core passes, with the config and head policy read as objects. */
export function pythonFixSettings(settings: FixSettings): PythonFixSettings {
  const config: NitpickerConfig = isPlainObject(settings.config) ? settings.config : {};
  return {
    ...settings,
    config,
    headPolicy: isPlainObject(settings.headPolicy) ? settings.headPolicy : {},
  };
}

export const entry: LanguageEntry = {
  doctor: pythonDoctor,
  analyzers: (config) => analyzersOf(createPythonAnalyzers(config.python)),
  configureAnalyzer: (analyzer, config) =>
    configuredRunnerAnalyzer(analyzer, config, {
      names: [PYTHON_ANALYZER_NAME],
      mutationName: MUTATION_ANALYZER_NAME,
      styleFiles: (name) =>
        name === PYTHON_ANALYZER_NAME ? pythonConfigFiles : mutationConfigFiles,
    }),
  fix: (settings) => fixPython(pythonFixSettings(settings)),
  notices: pythonNotices,
  recipes: PYTHON_RECIPES,
  describeProject: describePythonProject,
  conventions: () => ({ definitions: MEASURED_PYTHON_CONVENTIONS, styles: [pythonStyle] }),
};
