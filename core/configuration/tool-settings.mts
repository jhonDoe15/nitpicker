import path from 'node:path';
import { configError, DRIVE_LETTER, GLOB_CHARACTER, PARENT_SEGMENT } from '../../shared/config.mts';
import { isPlainObject } from './views/config-views.mts';
import { textOf, textsOf } from '../../shared/values/readers.mts';
import { validateTestTimeouts } from '../../shared/test-timeouts/resolve.mts';
import { suggestionOrAllowed } from '../../shared/messages/closest-match.mts';
import { DESCRIPTORS } from '../languages/descriptors.mts';

const {
  buildDeclaredTools,
  presets: GRADLE_PRESETS,
  projectToolConfigs,
  styleToolsOf,
} = DESCRIPTORS.java.settings;

type EngineSetting = {
  readonly key: string;
  readonly values: readonly string[];
  readonly meaning: string;
};

type ToolSettingKeys = ReadonlyMap<string, readonly string[]>;

const PRECEDENCE = 'precedence';
const ENGINE_KEY = 'engine';
const COMPILER_KEY = 'compiler';
const TYPED_LINTER_KEY = 'typedLinter';
const ESLINT = 'eslint';
const TYPESCRIPT = 'typescript';
const TESTS = 'tests';
const PROJECT_LAYER = 'project';
const NITPICKER_LAYER = 'nitpicker';

const TOOL_SETTING_KEYS: ToolSettingKeys = new Map([
  ['prettier', [PRECEDENCE]],
  ['jscpd', [PRECEDENCE]],
  ['stryker', [PRECEDENCE]],
  ['knip', [PRECEDENCE]],
  ['dependency-cruiser', [PRECEDENCE]],
  [ESLINT, [ENGINE_KEY, TYPED_LINTER_KEY, PRECEDENCE]],
  [TYPESCRIPT, [ENGINE_KEY, COMPILER_KEY, 'project', PRECEDENCE]],
  [TESTS, ['runner', 'timeouts', PRECEDENCE]],
]);
const ENGINES = new Map<string, EngineSetting>([
  [
    ESLINT,
    {
      key: ENGINE_KEY,
      values: ['oxlint', ESLINT],
      meaning: '"oxlint" runs the lint rules on oxlint (the default); "eslint" runs them on ESLint',
    },
  ],
  [
    TYPESCRIPT,
    {
      key: ENGINE_KEY,
      values: ['native', 'project'],
      meaning:
        '"native" type checks with TypeScript 7 (the default); "project" uses the project\'s own TypeScript',
    },
  ],
  [
    TESTS,
    {
      key: 'runner',
      values: DESCRIPTORS.typescript.settings.testRunners,
      meaning:
        "It names the runner that runs the project's tests; without it nitpicker follows the project's test scripts, runner config files, test-file imports and runner dependencies, and stops when they name several runners",
    },
  ],
]);
const CHOICES = new Map<string, EngineSetting>([
  [
    COMPILER_KEY,
    {
      key: COMPILER_KEY,
      values: ['tsgo', 'tsrs'],
      meaning:
        '"tsrs" runs tsrs, a Rust port of TypeScript 7 that answers like the TypeScript version it ' +
        'pins (the default when its binary is installed); "tsgo" runs TypeScript 7',
    },
  ],
  [
    TYPED_LINTER_KEY,
    {
      key: TYPED_LINTER_KEY,
      values: ['tsgolint', 'tsrs'],
      meaning:
        '"tsrs" runs the type-aware lint rules of oxlint in the linter inside tsrs (the default, except ' +
        'on Windows, with "compiler": "tsgo", and where nitpicker\'s engine cannot check its reports); ' +
        '"tsgolint" runs them in tsgolint',
    },
  ],
]);
const PRECEDENCE_KEYS = [PRECEDENCE];
const NITPICKER_FIRST_REJECTED = new Map([
  [
    'ktlint',
    "ktlint reads the project's .editorconfig natively, which always wins over nitpicker's measured conventions",
  ],
  [
    'ktfmt',
    "ktfmt reads the project's .editorconfig natively, which always wins over nitpicker's measured conventions",
  ],
  [
    'black',
    "black has no flag that switches string normalization back on, so nitpicker's quote style cannot win over the project's skip-string-normalization",
  ],
]);
export const ORDERED_PRECEDENCE_TOOLS = [...TOOL_SETTING_KEYS.keys()];
export const PRECEDENCE_LAYERS = [PROJECT_LAYER, NITPICKER_LAYER];

export function toolSettingKeysOf(preset: string | undefined): ToolSettingKeys {
  if (preset === 'rust') {
    return new Map();
  }
  const isGradle = preset !== undefined && GRADLE_PRESETS.includes(preset);
  if (isGradle || preset === 'python' || preset === 'go') {
    const names = [
      ...(isGradle ? [...projectToolConfigs.keys(), ...buildDeclaredTools] : []),
      ...styleToolsOf(preset),
    ];
    return new Map([...names, 'jscpd'].map((tool) => [tool, PRECEDENCE_KEYS]));
  }
  return TOOL_SETTING_KEYS;
}

export function validateTools(tools: unknown, preset: string | undefined): void {
  const toolSettingKeys = toolSettingKeysOf(preset);
  if (!isPlainObject(tools)) {
    throw configError('"tools" must be an object keyed by tool name');
  }
  for (const [name, settings] of Object.entries(tools)) {
    validateToolSettings(name, settings, toolSettingKeys);
  }
}

function validateToolSettings(
  name: string,
  settings: unknown,
  toolSettingKeys: ToolSettingKeys,
): void {
  const allowedKeys = toolSettingKeys.get(name);
  if (allowedKeys === undefined) {
    throw configError(
      `"tools" names unknown tool "${name}"${suggestionOrAllowed(name, [...toolSettingKeys.keys()], 'Supported tools with this preset')}`,
    );
  }
  if (!isPlainObject(settings)) {
    throw configError(`"tools.${name}" must be an object`);
  }
  validateSettingKeys(name, settings, allowedKeys);
  const engine = ENGINES.get(name);
  if (engine !== undefined) {
    validateEngineSettings(name, settings, engine);
    if (!Object.hasOwn(settings, PRECEDENCE)) {
      return;
    }
  }
  validatePrecedence(settings[PRECEDENCE], name);
  validatePrecedenceOrder(settings[PRECEDENCE], name);
}

function validateSettingKeys(name: string, settings: object, allowedKeys: readonly string[]): void {
  const first = Object.keys(settings).find((key) => !allowedKeys.includes(key));
  if (first !== undefined) {
    throw configError(
      `"tools.${name}" has unknown key "${first}"${suggestionOrAllowed(first, allowedKeys)}`,
    );
  }
}

export function engineOf(tool: string): EngineSetting | undefined {
  return ENGINES.get(tool);
}

export function choiceOf(key: string): EngineSetting | undefined {
  return CHOICES.get(key);
}

export function nitpickerFirstReason(tool: string): string | undefined {
  return NITPICKER_FIRST_REJECTED.get(tool);
}

function validateEngineSettings(
  name: string,
  settings: Record<string, unknown>,
  engine: EngineSetting,
): void {
  for (const setting of [engine, ...CHOICES.values()]) {
    validateChoice(name, settings[setting.key], setting);
  }
  if (name === TESTS && settings['timeouts'] !== undefined) {
    validateTestTimeouts(settings['timeouts']);
  }
  if (name === TESTS && Object.hasOwn(settings, PRECEDENCE)) {
    validatePrecedence(settings[PRECEDENCE], name);
  }
  if (name === TYPESCRIPT) {
    validateTypeScriptProject(settings['project']);
    validateTypeScriptPrecedence(settings);
  }
}

function validatePrecedenceOrder(precedence: unknown, name: string): void {
  const layers = textsOf(precedence);
  const reason = NITPICKER_FIRST_REJECTED.get(name);
  if (reason !== undefined && layers[0] === NITPICKER_LAYER && layers.length > 1) {
    throw configError(`"tools.${name}.precedence" must list "project" first: ${reason}`);
  }
}

function validateChoice(
  name: string,
  chosen: unknown,
  { key, values, meaning }: EngineSetting,
): void {
  if (chosen !== undefined && !values.includes(textOf(chosen))) {
    throw configError(`"tools.${name}.${key}" must be ${choiceList(values)}. ${meaning}`);
  }
}

function choiceList(values: readonly string[]): string {
  const quoted = values.map((value) => `"${value}"`);
  return `${quoted.slice(0, -1).join(', ')} or ${quoted.slice(-1).join('')}`;
}

function validatePrecedence(precedence: unknown, name: string): void {
  const isValid =
    Array.isArray(precedence) &&
    precedence.length > 0 &&
    textsOf(precedence).every((layer) => PRECEDENCE_LAYERS.includes(layer)) &&
    new Set(precedence).size === precedence.length;
  if (!isValid) {
    throw configError(
      `"tools.${name}.precedence" must list "project", "nitpicker" or both, each once${ORDERED_PRECEDENCE_TOOLS.includes(name) ? ', highest first' : ''}`,
    );
  }
}

function validateTypeScriptPrecedence(settings: Record<string, unknown>): void {
  if (!Object.hasOwn(settings, PRECEDENCE)) {
    return;
  }
  validatePrecedence(settings[PRECEDENCE], TYPESCRIPT);
  if (settings['project'] !== undefined) {
    throw configError(
      '"tools.typescript.precedence" cannot be combined with "tools.typescript.project": the selected config already keeps its own compiler options and nitpicker adds no strict flags to it',
    );
  }
}

function leavesProject(normalized: string): boolean {
  return (
    path.posix.isAbsolute(normalized) ||
    DRIVE_LETTER.test(normalized) ||
    PARENT_SEGMENT.test(normalized)
  );
}

function isProjectConfigPath(normalized: string): boolean {
  return (
    normalized.trim().length > 0 &&
    !normalized.includes('\0') &&
    !leavesProject(normalized) &&
    !GLOB_CHARACTER.test(normalized) &&
    normalized.endsWith('.json')
  );
}

function validateTypeScriptProject(project: unknown): void {
  if (project === undefined) {
    return;
  }
  const normalized = typeof project === 'string' ? project.replaceAll('\\', '/') : '';
  if (!isProjectConfigPath(normalized)) {
    throw configError('"tools.typescript.project" must name a JSON config file inside the project');
  }
}
