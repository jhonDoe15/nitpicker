import {
  COMPILER_DIAGNOSTIC,
  EXCEPTION_KEYS,
  EXCEPTION_PARENT_SEGMENT,
  WINDOWS_SEPARATOR,
} from '../../../shared/exceptions/validation.mts';
import { rulesUnreportedBy } from '../../../shared/exceptions/presets/preset-rules.mts';
import { GLOB_PROBLEMS } from '../../../shared/globs/glob-problems.mts';
import { WORD_CHARACTER } from '../../../shared/messages/exception-sentence.mts';
import {
  FUNCTION_EXCEPTION_RULES,
  FUNCTION_REQUIRED_RULES,
  NAME_EXCEPTION_RULES,
} from '../../../shared/policy.mts';
import type { PresetId } from '../../../shared/languages/presets.mts';
import { PACKAGE_EXCEPTION_RULES } from '../../../shared/project-rules/hygiene-rules.mts';
import { NITPICKER_RULES, RENAMED_TYPESCRIPT_RULES } from '../validate.mts';
import {
  ABSOLUTE_PATH,
  ref,
  nonEmptyString,
  never,
  ruleSpellings,
  type JsonSchema,
} from './schema-parts.mts';
import { DESCRIPTORS } from '../../languages/descriptors.mts';

const { java, python, go, rust } = DESCRIPTORS;
const KOTLIN_EXCEPTION_RULES = java.kotlin.exceptionRules;
const KOTLIN_DEPRECATED_RULES = java.kotlin.deprecatedRules;
const DETEKT_RULE = java.kotlin.detektRule;
const JAVA_TOOLS = java.settings.tools;
const JAVA_EXCEPTION_RULES = java.settings.exceptionRules;
const PYTHON_TOP_LEVEL_EXCEPTION_RULES = python.settings.topLevelExceptionRules;
const GO_EXCEPTION_RULES = go.settings.exceptionRules;
const GO_LINT_TOOLS = go.settings.lintTools;
const RUST_EXCEPTION_RULES = rust.settings.exceptionRules;
const RUST_LINT_TOOLS = rust.settings.lintTools;

const NOT_BLANK = String.raw`\S`;

const exceptionGlob: JsonSchema = {
  type: 'string',
  allOf: [
    { pattern: NOT_BLANK },
    never(ABSOLUTE_PATH),
    never(WINDOWS_SEPARATOR.source),
    never(EXCEPTION_PARENT_SEGMENT.source),
  ],
};

const entryProperties: Readonly<Record<string, JsonSchema>> = {
  rule: {
    description:
      'The rule to lift, as a finding prints it: a nitpicker rule such as "file-lines-limit", an ESLint, ruff or other tool rule, or "<tool>/<rule>" (for example "pmd/UnusedPrivateField"). The message of each finding prints the whole entry to copy.',
    ...nonEmptyString,
    ...never(COMPILER_DIAGNOSTIC.source),
  },
  paths: {
    description:
      'Globs, relative to the project root with "/" separators, of the files (or folders, for folder rules) the rule is lifted for.',
    type: 'array',
    minItems: 1,
    items: ref('exceptionGlob'),
  },
  packages: {
    description:
      'Package names the unused-dependency, unlisted-dependency or unresolved-import rule is lifted for.',
    type: 'array',
    minItems: 1,
    items: nonEmptyString,
  },
  function: {
    description:
      'The name of the one function the rule is lifted for. Only for the function and coverage rules; required for changed-branch-coverage.',
    type: 'string',
    pattern: NOT_BLANK,
  },
  name: {
    description:
      'The name of the one declaration the rule is lifted for. Only for the dead-code rules "exports" and "types".',
    type: 'string',
    pattern: NOT_BLANK,
  },
  reason: {
    description:
      'Why the rule is lifted here. Required, and it must say something: the "..." a message prints is refused.',
    type: 'string',
    pattern: WORD_CHARACTER.source,
  },
};

const FUNCTION_KEY = 'function';

const narrowings = (
  [
    [FUNCTION_KEY, 'functionRule'],
    ['name', 'nameRule'],
    ['packages', 'packageRule'],
  ] as const
).map(([key, rules]) => ({
  if: { required: [key] },
  then: { properties: { rule: ref(rules) } },
}));

const exception = {
  description: 'One rule lifted for some paths.',
  type: 'object',
  additionalProperties: false,
  required: ['rule', 'paths', 'reason'],
  properties: Object.fromEntries(EXCEPTION_KEYS.map((key) => [key, entryProperties[key]])),
  allOf: [
    ...narrowings,
    {
      if: { required: ['rule'], properties: { rule: ref('functionRequiredRule') } },
      then: { required: [FUNCTION_KEY] },
    },
    { not: { required: [FUNCTION_KEY, 'name'] } },
  ],
};

export const exceptionDefinitions: Readonly<Record<string, JsonSchema>> = {
  exception,
  exceptionGlob,
  functionRule: { enum: ruleSpellings(FUNCTION_EXCEPTION_RULES) },
  functionRequiredRule: { enum: ruleSpellings(FUNCTION_REQUIRED_RULES) },
  nameRule: { enum: ruleSpellings(NAME_EXCEPTION_RULES) },
  packageRule: { enum: ruleSpellings(PACKAGE_EXCEPTION_RULES) },
  nitpickerRule: { enum: ruleSpellings(NITPICKER_RULES) },
};

export function exceptionList(
  description: string,
  itemRestrictions: readonly JsonSchema[] = [],
): JsonSchema {
  return {
    description,
    type: 'array',
    items:
      itemRestrictions.length === 0
        ? ref('exception')
        : { allOf: [ref('exception'), ...itemRestrictions] },
  };
}

function ruleIs(rule: JsonSchema): JsonSchema {
  return { properties: { rule } };
}

export const pythonTopLevelRestriction = ruleIs({
  enum: ruleSpellings(PYTHON_TOP_LEVEL_EXCEPTION_RULES),
});

export const pythonOwnRestriction = ruleIs({
  not: {
    enum: ruleSpellings([...PYTHON_TOP_LEVEL_EXCEPTION_RULES, ...rulesUnreportedBy('python')]),
  },
});

const ownGlobChecks = GLOB_PROBLEMS.flatMap(({ pattern }) =>
  pattern === undefined ? [] : [never(pattern.source)],
);

const javaFinding: JsonSchema = { pattern: `^(?:${JAVA_TOOLS.join('|')})/[\\s\\S]` };

function neverUnreportedBy(preset: PresetId): JsonSchema {
  return { not: { enum: ruleSpellings(rulesUnreportedBy(preset)) } };
}

export const javaRestriction = ruleIs({
  ...neverUnreportedBy('java'),
  anyOf: [{ enum: ruleSpellings(JAVA_EXCEPTION_RULES) }, javaFinding],
});

export const kotlinRestriction = ruleIs({
  ...neverUnreportedBy('kotlin'),
  anyOf: [
    { enum: ruleSpellings(KOTLIN_EXCEPTION_RULES) },
    {
      enum: ruleSpellings(KOTLIN_DEPRECATED_RULES),
      deprecated: true,
      description: 'A deprecated spelling that still works; it names effects/IoCallInLoop.',
    },
    { pattern: DETEKT_RULE.source },
    javaFinding,
  ],
});

export const goRestriction = ruleIs({
  anyOf: [
    { enum: ruleSpellings(GO_EXCEPTION_RULES) },
    { pattern: `^(?:${GO_LINT_TOOLS.join('|')})/[\\s\\S]` },
  ],
});

export const rustRestriction = ruleIs({
  anyOf: [
    { enum: ruleSpellings(RUST_EXCEPTION_RULES) },
    { pattern: `^(?:${RUST_LINT_TOOLS.join('|')})/[\\s\\S]` },
  ],
});

export const pathProblemRestriction: JsonSchema = {
  properties: { paths: { items: { allOf: ownGlobChecks } } },
};

export const typescriptRestrictions: readonly JsonSchema[] = [
  ruleIs({ not: { enum: RENAMED_TYPESCRIPT_RULES } }),
  ruleIs(neverUnreportedBy('typescript')),
  {
    if: { required: ['rule'], properties: { rule: { pattern: '^formatjs/' } } },
    then: ruleIs({ enum: DESCRIPTORS.typescript.settings.i18nRuleIds }),
  },
  {
    if: { required: ['rule'], properties: { rule: ref('nitpickerRule') } },
    then: pathProblemRestriction,
  },
];
