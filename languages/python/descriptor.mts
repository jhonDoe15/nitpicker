import { isPythonTouchedRule } from './catalog/rules/touched-rules.mts';
import type { ConventionDefinition } from '../../core/conventions/typed/convention-types.mts';
import { existsSync } from 'node:fs';
import { insideFolder } from '../../shared/paths/contained-path.mts';
import { TYPESCRIPT_ONLY_KEYS } from '../../shared/config.mts';
import { liftsOnlyRules } from '../../shared/exceptions/validation.mts';
import type { NitpickerConfig } from '../../shared/values/config-types.mts';
import { condaEnvironmentName, condaFile } from './catalog/conda-file.mts';
import {
  ENVIRONMENTS,
  FORMATTERS,
  MINIMUM_PYTHON,
  PYTHON_TEST_RUNNERS,
  PYTHON_TOP_LEVEL_EXCEPTION_RULES,
  SETTING_KEYS,
  TYPE_CHECKERS,
  validatePythonConfig,
  WINDOWS_ABSOLUTE,
} from './catalog/python-config.mts';
import { PYTHON_CONVENTIONS } from './catalog/python-conventions.mts';
import { detectSourceRoots, readFileEntries, requirementFiles } from './catalog/python-project.mts';
import { pythonSpans } from './catalog/spans/python-spans.mts';
import { selectedFixers } from './catalog/rules/selected-fixers.mts';

const PYTHON_MARKERS = ['pyproject.toml', 'setup.py', 'setup.cfg'];

function validate(config: NitpickerConfig): void {
  const kept = liftsOnlyRules(config.exceptions, PYTHON_TOP_LEVEL_EXCEPTION_RULES)
    ? ['exceptions', 'tools']
    : ['tools'];
  validatePythonConfig(
    config,
    TYPESCRIPT_ONLY_KEYS.filter((key) => !kept.includes(key)),
  );
}

function layoutRoots({ headProjectRoot }: { readonly headProjectRoot: string }): string[] {
  return PYTHON_MARKERS.some((marker) =>
    existsSync(insideFolder(headProjectRoot, marker, 'Python marker')),
  )
    ? detectSourceRoots(headProjectRoot)
    : [];
}

export const descriptor = {
  validate,
  isTouchedRule: isPythonTouchedRule,
  conventions: (): readonly ConventionDefinition[] => PYTHON_CONVENTIONS,
  fixers: selectedFixers,
  spanCommands: [{ extensions: ['.py'], read: pythonSpans }],
  layoutRoots,
  settings: {
    topLevelExceptionRules: PYTHON_TOP_LEVEL_EXCEPTION_RULES,
    environments: ENVIRONMENTS,
    formatters: FORMATTERS,
    testRunners: PYTHON_TEST_RUNNERS,
    keys: SETTING_KEYS,
    typeCheckers: TYPE_CHECKERS,
    windowsAbsolute: WINDOWS_ABSOLUTE,
  },
  init: {
    condaEnvironmentName,
    condaFile,
    minimumPython: MINIMUM_PYTHON,
    readFileEntries,
    requirementFiles,
  },
};
