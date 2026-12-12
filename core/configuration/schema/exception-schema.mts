import { KOTLIN_EXCEPTION_RULES } from '../../../languages/java/catalog/kotlin/rules/kotlin-rule-list.mts';
import {
  COMPILER_DIAGNOSTIC,
  EXCEPTION_KEYS,
  EXCEPTION_PARENT_SEGMENT,
  WINDOWS_SEPARATOR,
} from '../../../shared/exceptions/validation.mts';
import { GLOB_PROBLEMS } from '../../../shared/globs/glob-problems.mts';
import { WORD_CHARACTER } from '../../../shared/messages/exception-sentence.mts';
import {
  FUNCTION_EXCEPTION_RULES,
  FUNCTION_REQUIRED_RULES,
  NAME_EXCEPTION_RULES,
} from '../../../shared/policy.mts';
import { PACKAGE_EXCEPTION_RULES } from '../../../shared/project-rules/hygiene-rules.mts';
import { PYTHON_TOP_LEVEL_EXCEPTION_RULES } from '../../../languages/python/catalog/python-config.mts';
import { JAVA_TOOLS } from '../../../languages/java/catalog/gradle-presets.mts';
import { JAVA_EXCEPTION_RULES } from '../../../languages/java/catalog/java-config.mts';
import { KOTLIN_DEPRECATED_RULES } from '../../../languages/java/catalog/kotlin/kotlin-settings.mts';
import { DETEKT_RULE } from '../../../languages/java/catalog/kotlin/kotlin-exceptions.mts';
import { GO_EXCEPTION_RULES, GO_LINT_TOOLS } from '../../../languages/go/catalog/go-config.mts';
import {
  RUST_EXCEPTION_RULES,
  RUST_LINT_TOOLS,
} from '../../../languages/rust/catalog/rust-config.mts';
import { i18nRuleIds } from '../../../languages/typescript/preset/eslint-config/i18n/i18n-rules.mts';
import { NITPICKER_RULES, RENAMED_TYPESCRIPT_RULES } from '../validate.mts';
import {
  ABSOLUTE_PATH,
  ref,
  nonEmptyString,
  never,
  ruleSpellings,
  type JsonSchema,
} from './schema-parts.mts';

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

const narrowings = (
  [
    ['function', 'functionRule'],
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
      then: { required: ['function'] },
    },
    { not: { required: ['function', 'name'] } },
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
  not: { enum: ruleSpellings(PYTHON_TOP_LEVEL_EXCEPTION_RULES) },
});

const ownGlobChecks = GLOB_PROBLEMS.flatMap(({ pattern }) =>
  pattern === undefined ? [] : [never(pattern.source)],
);

const javaFinding: JsonSchema = { pattern: `^(?:${JAVA_TOOLS.join('|')})/[\\s\\S]` };

export const javaRestriction = ruleIs({
  anyOf: [{ enum: ruleSpellings(JAVA_EXCEPTION_RULES) }, javaFinding],
});

export const kotlinRestriction = ruleIs({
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
  {
    if: { required: ['rule'], properties: { rule: { pattern: '^formatjs/' } } },
    then: ruleIs({ enum: i18nRuleIds }),
  },
  {
    if: { required: ['rule'], properties: { rule: ref('nitpickerRule') } },
    then: pathProblemRestriction,
  },
];
