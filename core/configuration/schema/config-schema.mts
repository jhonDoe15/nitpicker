import { textsOf } from '../../../shared/values/readers.mts';
import { SCHEMA_KEY, THRESHOLD_KEYS, TYPESCRIPT_ONLY_KEYS } from '../../../shared/config.mts';
import { factRuleSettings } from '../../../shared/project-rules/fact-rules.mts';
import { conventionDefinitions } from '../../conventions/definitions.mts';
import { KEYS, NITPICKER_RULES, SUPPORTED_PRESETS } from '../validate.mts';
import { HEAD_NAMES } from '../project-checks/project-config.mts';
import { LAYOUT_KEYS, layoutKeysFor } from '../scopes/layout-settings.mts';
import * as areas from './area-schemas.mts';
import * as languageAreas from './languages/language-schemas.mts';
import { conventionProperties, history, protocols, spring } from './setting-schemas.mts';
import {
  exceptionDefinitions,
  exceptionList,
  goRestriction,
  rustRestriction,
  javaRestriction,
  kotlinRestriction,
  pathProblemRestriction,
  pythonTopLevelRestriction,
  typescriptRestrictions,
} from './exception-schema.mts';
import {
  enumeration,
  forbid,
  nonEmptyString,
  projectPath,
  sharedDefinitions,
  stringArray,
  without,
  type JsonSchema,
} from './schema-parts.mts';

const PYTHON = 'python';
const TYPESCRIPT = 'typescript';
import { THRESHOLD_PRESETS, type SchemaTable } from '../views/schema-views.mts';
import { keysByTool, tools, toolsByPreset } from './tools-schema.mts';
import { toolSettingKeysOf } from '../tool-settings.mts';
import { MAX_TIMER_MS, MINUTE_MS } from '../../../shared/analyzer-timeouts/analyzer-timeouts.mts';
import { DESCRIPTORS } from '../../languages/descriptors.mts';

const GRADLE_PRESETS: readonly string[] = DESCRIPTORS.java.settings.presets;
const NATIVE_LINE_LENGTH = DESCRIPTORS.java.settings.nativeLineLength;

export const SCHEMA_URL =
  'https://raw.githubusercontent.com/jhonDoe15/nitpicker/main/spec/config.schema.json';

const SCOPE_KEYS = TYPESCRIPT_ONLY_KEYS.filter((key) => !['exceptions', 'tools'].includes(key));

const TOP_LEVEL: SchemaTable = {
  [SCHEMA_KEY]: {
    description:
      'The JSON Schema of this file, for editor completion and checks. nitpicker ignores it.',
    type: 'string',
  },
  base: {
    description:
      'The base ref used when neither --base nor a CI target branch is given. Never HEAD or the commit you are on.',
    ...nonEmptyString,
    not: { enum: HEAD_NAMES },
  },
  preset: enumeration(
    'The preset; typescript when absent. Java, Kotlin, Python, Go and Rust are never detected.',
    SUPPORTED_PRESETS,
  ),
  disable: stringArray(
    'Analyzer names to turn off, without duplicates. Turning one off also turns off the analyzers that depend on it.',
    { uniqueItems: true },
  ),
  thresholds: areas.thresholds,
  exclude: stringArray('Globs, relative to the project root, of files every analyzer skips.'),
  layout: areas.layout,
  exceptions: exceptionList(
    'Rules lifted for some paths. Each finding prints the entry that lifts it.',
  ),
  react: areas.react,
  i18n: areas.i18n,
  analyzers: areas.analyzers,
  customRules: {
    description:
      'Rule files (YAML or JSON) or folders of them, inside the project, run with the ones in ' +
      '.nitpicker/rules/. TypeScript, JavaScript and Java presets.',
    type: 'array',
    minItems: 1,
    items: projectPath,
  },
  analyzerTimeoutMinutes: {
    description:
      'Minutes each named analyzer may run before it is stopped. A deadline is not policy: it leaves the policy hash alone.',
    type: 'object',
    propertyNames: { pattern: '\\S' },
    additionalProperties: {
      type: 'integer',
      minimum: 1,
      maximum: Math.floor(MAX_TIMER_MS / MINUTE_MS),
    },
  },
  legacyInventory: {
    description:
      'Path of the legacy inventory inside the project; nitpicker.legacy.json when absent.',
    ...projectPath,
  },
  duplicates: areas.duplicates,
  python: languageAreas.python,
  tools,
  testConsole: areas.testConsole,
  protocols,
  kotlin: languageAreas.kotlin,
  java: languageAreas.java,
  go: languageAreas.go,
  spring,
  history,
  conventions: {
    description: 'Pins a style that nitpicker otherwise measures from the project.',
    type: 'object',
  },
  extends: {
    description:
      'Path of the .json config this one builds on, relative to this file and inside the repository. Settings set here replace the shared ones.',
    type: 'string',
    minLength: 1,
    pattern: '\\.json$',
    not: { pattern: '^(/|[A-Za-z]:)' },
  },
  projects: {
    description:
      'At the top of a monorepo: the project folders (globs allowed), each with an optional preset. A folder that declares a workspace stands for its members unless "expand" is false. An empty array keeps the repository one project.',
    type: 'array',
    uniqueItems: true,
    items: {
      anyOf: [
        projectPath,
        {
          type: 'object',
          additionalProperties: false,
          required: ['path'],
          properties: {
            path: projectPath,
            preset: { enum: SUPPORTED_PRESETS },
            expand: {
              description:
                'false keeps a folder that declares a workspace one project instead of gating each member.',
              type: 'boolean',
            },
            settings: {
              description:
                "Settings of this entry's project, layered over its own config; a folder listed twice, with two presets, takes each entry's settings for that preset.",
              type: 'object',
            },
          },
        },
      ],
    },
  },
};

function unavailableKeys(preset: string): string[] {
  return [
    ...(preset === TYPESCRIPT
      ? []
      : SCOPE_KEYS.filter((key) => preset !== 'javascript' || key !== 'react')),
    ...(preset === PYTHON ? [] : [PYTHON]),
    ...(preset === 'kotlin' ? [] : ['kotlin']),
    ...(preset === 'go' ? [] : ['go']),
    ...(GRADLE_PRESETS.includes(preset) ? [] : ['spring', 'java']),
    ...(factRuleSettings(preset).includes('testConsole') ? [] : ['testConsole']),
    ...(factRuleSettings(preset).includes('protocols') ? [] : ['protocols']),
  ];
}

function unavailableThresholds(preset: string): string[] {
  return [
    ...THRESHOLD_KEYS.filter(
      (key) => THRESHOLD_PRESETS[key] !== undefined && !THRESHOLD_PRESETS[key].includes(preset),
    ),
    ...(Object.hasOwn(NATIVE_LINE_LENGTH, preset) ? ['lineLength'] : []),
  ];
}

const RULE_RESTRICTIONS: SchemaTable = {
  java: javaRestriction,
  kotlin: kotlinRestriction,
  go: goRestriction,
  rust: rustRestriction,
};

function exceptionsFor(preset: string): JsonSchema {
  if (preset === PYTHON) {
    return { items: { allOf: [pythonTopLevelRestriction, pathProblemRestriction] } };
  }
  return [TYPESCRIPT, 'javascript'].includes(preset)
    ? {
        items: {
          allOf: typescriptRestrictions,
          properties: { rule: { examples: NITPICKER_RULES } },
        },
      }
    : { items: { allOf: [RULE_RESTRICTIONS[preset], pathProblemRestriction] } };
}

function forbidding(key: string, forbidden: readonly string[]): JsonSchema {
  return forbidden.length === 0 ? {} : { [key]: { properties: forbid(forbidden) } };
}

function toolRestrictions(preset: string): JsonSchema {
  const forbidden = forbid(without(textsOf(toolsByPreset[preset]), Object.keys(tools.properties)));
  const narrowed = [...toolSettingKeysOf(preset)].flatMap(
    ([tool, keys]): [string, JsonSchema][] => {
      const extra = without(keys, textsOf(keysByTool.get(tool)));
      return extra.length === 0 ? [] : [[tool, { properties: forbid(extra) }]];
    },
  );
  return { ...forbidden, ...Object.fromEntries(narrowed) };
}

function presetProperties(preset: string): JsonSchema {
  return {
    ...forbidding('thresholds', unavailableThresholds(preset)),
    ...forbidding('layout', without(layoutKeysFor(preset, CO_CHANGE_ON), LAYOUT_KEYS)),
    tools: { properties: toolRestrictions(preset) },
    conventions: conventionProperties(conventionDefinitions(preset)),
    exceptions: exceptionsFor(preset),
    ...forbid(unavailableKeys(preset)),
  };
}

const CO_CHANGE_ON = { coChange: true };

function coChangeOnlyLayout(preset: string): JsonSchema[] {
  const keys = without(layoutKeysFor(preset), layoutKeysFor(preset, CO_CHANGE_ON));
  return keys.length === 0
    ? []
    : [
        {
          if: {
            not: {
              required: ['history'],
              properties: {
                history: { required: ['coChange'], properties: { coChange: { const: true } } },
              },
            },
          },
          then: { properties: { layout: { properties: forbid(keys) } } },
        },
      ];
}

function presetBlock(preset: string): JsonSchema {
  const layoutRules = coChangeOnlyLayout(preset);
  return {
    if:
      preset === TYPESCRIPT
        ? { properties: { preset: { const: preset } } }
        : { properties: { preset: { const: preset } }, required: ['preset'] },
    then: {
      properties: presetProperties(preset),
      ...(layoutRules.length === 0 ? {} : { allOf: layoutRules }),
    },
  };
}

function topLevelProperties(): JsonSchema {
  const missing = KEYS.filter((key) => TOP_LEVEL[key] === undefined);
  if (missing.length > 0) {
    throw new Error(`The config schema has no entry for ${missing.join(', ')}`);
  }
  return Object.fromEntries([SCHEMA_KEY, ...KEYS].map((key) => [key, TOP_LEVEL[key]]));
}

export function buildConfigSchema(): JsonSchema {
  return {
    $schema: 'http://json-schema.org/draft-07/schema#',
    $id: SCHEMA_URL,
    title: 'nitpicker.config.json',
    description:
      'Configuration of nitpicker, a quality gate for code written by coding agents. Generated from the definitions the validator reads (npm run gen:schema).',
    type: 'object',
    additionalProperties: false,
    properties: topLevelProperties(),
    allOf: SUPPORTED_PRESETS.map(presetBlock),
    definitions: { ...sharedDefinitions, ...exceptionDefinitions },
  };
}
