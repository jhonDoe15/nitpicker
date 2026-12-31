import { textOf } from '../../../../shared/values/readers.mts';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { escapeRegExp } from '../../../../shared/paths/glob.mts';

const GRADLE_DIRECTORY = path.resolve(import.meta.dirname, '../../gradle');
const INLINE_CHECKSTYLE_FILTERS = [
  'SuppressWarningsFilter',
  'SuppressWarningsHolder',
  'SuppressionCommentFilter',
  'SuppressWithNearbyCommentFilter',
  'SuppressWithNearbyTextFilter',
  'SuppressWithPlainTextCommentFilter',
  'SuppressionXpathFilter',
];
const FORMATTER_CONFLICTS = ['TextBlockGoogleStyleFormatting'];
const TREE_WALKER = '<module name="TreeWalker">';
const CHECKER = /<module name="Checker">/u;
const GOES_ON = '<property name="haltOnException" value="false"/>';
const RELAXED_NAME = '^[a-z]([a-z0-9][a-zA-Z0-9]*)?$';
const METHOD_NAME = /(<module name="MethodName">\s*<property name="format"\s+value=")[^"]*(")/u;
const ILLEGAL_TEXT =
  /(<module name="IllegalTokenText">(?:(?!<\/module>)[\s\S])*?<property name="format"\s+value=")([^"]*)(?=")/u;
const UNESCAPED_BACKSLASH = '(?&lt;!\\\\)(?:\\\\\\\\)*';
const TODO_FORMAT =
  /<module name="TodoComment">\s*<property name="id" value="TodoFormat"\/>[\s\S]*?<\/module>/u;
const TODO_CASE =
  '<module name="TodoComment"><property name="id" value="TodoFormat"/>' +
  '<property name="format" value="^[ \\t]*(?!TODO\\b)(?i:TODO)\\b"/>' +
  '<message key="todo.match" value="The TODO tag must be written in capitals."/></module>';
const FIELD_RULE = 'GoogleNonConstantFieldName';
const NON_CONSTANT_FIELD_NAME = /<module name="GoogleNonConstantFieldName"\s*\/>/u;
const NO_DIGIT_UNDERSCORE = '^[^_]*$|(?&lt;!\\d)_|_(?!\\d)';
const FIELD_MESSAGE =
  "Non-constant field name ''{0}'' must be lowerCamelCase: start lowercase, contain only " +
  'letters and digits, and not follow a single lowercase letter with an uppercase one.';
const DIGIT_UNDERSCORE_MESSAGE =
  "Non-constant field name ''{0}'' must be lowerCamelCase, with no underscore, not even between " +
  'digits.';
const XML_COMMENT = /<!--[\s\S]*?-->/gu;
const ALWAYS_SUPPRESSED = /<suppress\s+checks="([^"]*)"\s+files="\."\s*\/>/gu;
const ALWAYS_SUPPRESSED_ID = /<suppress\s+id="([^"]*)"\s+files="\."\s*\/>/gu;
const LEAF_MODULE = /<module name="([^"]+)"\s*(?:\/>|>(?:(?!<module )[\s\S])*?<\/module>)/gu;
const KEPT_MODULE = /(?:Filter|Holder)$/u;
const SUPPRESSIONS = {
  formatted: 'checkstyle-suppressions.xml',
  unformatted: 'checkstyle-suppressions-unformatted.xml',
  spring: 'checkstyle-suppressions-spring.xml',
} as const;
const SUPPRESSION_PATHS = {
  formatted: path.join(GRADLE_DIRECTORY, SUPPRESSIONS.formatted),
  unformatted: path.join(GRADLE_DIRECTORY, SUPPRESSIONS.unformatted),
  spring: path.join(GRADLE_DIRECTORY, SUPPRESSIONS.spring),
} as const;
export type Formatting = keyof typeof SUPPRESSIONS;
type Edit = {
  readonly pattern: RegExp;
  readonly replacement: (...groups: string[]) => string;
  readonly name: string;
};

const TEST_ANNOTATION =
  "[matches(@text, '^(Test|ParameterizedTest|RepeatedTest|TestFactory|TestTemplate)$')]";
const ABBREVIATION = 'AbbreviationAsWordInName';
const JMX_PREFIX = "replace(@text, 'MX?Bean$', '')";
const NAME_WORDS = `if (parent::INTERFACE_DEF) then ${JMX_PREFIX} else @text`;
const WITHOUT_ARTICLES = `replace(${NAME_WORDS}, 'A\\p{Lu}\\p{Ll}{2}', 'Word')`;
const JOOQ_TABLE = "[@text = 'TableImpl' or @text = 'CustomTable']";
const JOOQ_COLUMNS =
  "//CLASS_DEF[//DOT[IDENT[1][@text = 'org']][IDENT[2][@text = 'jooq']]]" +
  `[./EXTENDS_CLAUSE/IDENT${JOOQ_TABLE} or ./EXTENDS_CLAUSE/DOT/IDENT[last()]${JOOQ_TABLE}]` +
  '/OBJBLOCK/VARIABLE_DEF[not(./MODIFIERS/LITERAL_STATIC)]' +
  "[./TYPE/IDENT[@text = 'TableField'] or ./TYPE/DOT/IDENT[last()][@text = 'TableField']]" +
  '[not(./TYPE/ARRAY_DECLARATOR)]' +
  "/IDENT[matches(@text, '^[A-Z][A-Z0-9_]*$')]";
const DISTANCE = 'VariableDeclarationUsageDistance';
function objectOf(calls: string): string {
  const argument = `parent::EXPR[parent::ELIST[${calls}]]`;
  return (
    "IDENT[matches(@text, '^[\\p{Ll}_$]')]" +
    '[parent::DOT[parent::METHOD_CALL] and following-sibling::IDENT' +
    ` or ${argument} or preceding-sibling::LITERAL_THIS and` +
    ` parent::DOT[parent::DOT[parent::METHOD_CALL] or ${argument}]]`
  );
}
const READ = objectOf('parent::METHOD_CALL');
const TOUCHED = objectOf('parent::METHOD_CALL or parent::LITERAL_NEW');
const AT_ONCE =
  'not(ancestor::*[self::LAMBDA or self::OBJBLOCK]' +
  '[ancestor::VARIABLE_DEF/IDENT[@text = $name/@text]])';
const CLOCK_READ =
  '//SLIST/VARIABLE_DEF[some $name in ./IDENT,' +
  ` $call in ./ASSIGN/descendant::METHOD_CALL[${AT_ONCE}]/DOT satisfies` +
  " $call[IDENT[1][@text = 'System'] and IDENT[2][@text = ('nanoTime', 'currentTimeMillis')]" +
  " or IDENT[1][@text = 'Instant'] and IDENT[2][@text = 'now']]]";
const SNAPSHOT =
  '//SLIST/VARIABLE_DEF[some $name in ./IDENT,' +
  ` $read in ./ASSIGN/descendant::${READ}[${AT_ONCE}],` +
  ' $use in following-sibling::*[descendant-or-self::IDENT[@text = $name/@text]][1],' +
  ' $between in following-sibling::*[count(following-sibling::*) gt count($use/following-sibling::*)]' +
  ` satisfies $between/descendant::${TOUCHED}[@text = $read/@text]]`;
const SCOPED_CHECKS: readonly (readonly [string, string])[] = [
  ['Indentation', '//TEXT_BLOCK_LITERAL_END'],
  [FIELD_RULE, JOOQ_COLUMNS],
  [FIELD_RULE, "//VARIABLE_DEF/IDENT[matches(@text, '^[a-z]$')]"],
  [
    ABBREVIATION,
    "//OBJBLOCK/VARIABLE_DEF/IDENT[contains(@text, '_') and matches(@text, '^[\\p{Lu}0-9_]+$')]",
  ],
  [
    ABBREVIATION,
    "//IDENT[contains(@text, 'A') or parent::INTERFACE_DEF]" +
      `[not(matches(${WITHOUT_ARTICLES}, '\\p{Lu}{2}'))]`,
  ],
  [DISTANCE, CLOCK_READ],
  [DISTANCE, SNAPSHOT],
  [
    'MethodName',
    `//METHOD_DEF[./MODIFIERS/ANNOTATION[./IDENT${TEST_ANNOTATION} or ./DOT/IDENT[last()]${TEST_ANNOTATION}]]` +
      "/IDENT[matches(@text, '^[a-z][a-zA-Z0-9]+(_[a-zA-Z0-9]+)*$')]",
  ],
  [
    'TypeName',
    "//OBJBLOCK/CLASS_DEF[./MODIFIERS/ANNOTATION[./IDENT[@text = 'Nested'] or ./DOT/IDENT[last()][@text = 'Nested']]]" +
      '/IDENT',
  ],
];

function moduleElement(name: string): RegExp {
  return new RegExp(`<module name="${escapeRegExp(name)}"\\s*(?:/>|>[\\s\\S]*?</module>)`, 'gu');
}

function withoutModules(text: string, names: readonly string[]): string {
  const left = names.reduce((current, name) => current.replaceAll(moduleElement(name), ''), text);
  const kept = names.filter((name) => left.includes(`"${name}"`));
  if (kept.length > 0) {
    throw new Error(`nitpicker could not remove ${kept.join(', ')} from google_checks.xml`);
  }
  return left;
}

function replaced(text: string, { pattern, replacement, name }: Edit): string {
  if (!pattern.test(text)) {
    throw new Error(`nitpicker could not find ${name} in google_checks.xml`);
  }
  return text.replace(pattern, replacement);
}

function scopedChecks() {
  return SCOPED_CHECKS.map(
    ([checks, query]) =>
      `<module name="SuppressionXpathSingleFilter"><property name="checks" value="${checks}"/>` +
      `<property name="query" value="${query}"/></module>`,
  ).join('\n');
}

function digitUnderscoreModule(check: string): string {
  return (
    `<module name="${check}"><property name="id" value="${FIELD_RULE}"/>` +
    `<property name="format" value="${NO_DIGIT_UNDERSCORE}"/>` +
    `<message key="name.invalidPattern" value="${DIGIT_UNDERSCORE_MESSAGE}"/></module>`
  );
}

function fieldNameModules() {
  return [
    `<module name="${FIELD_RULE}">`,
    `<message key="google.non.constant.field.name.format" value="${FIELD_MESSAGE}"/></module>`,
    digitUnderscoreModule('MemberName'),
    digitUnderscoreModule('StaticVariableName'),
  ].join('');
}

const EDITS: readonly Edit[] = [
  {
    pattern: METHOD_NAME,
    replacement: (_whole, head, tail) => `${head}${RELAXED_NAME}${tail}`,
    name: 'MethodName',
  },
  {
    pattern: ILLEGAL_TEXT,
    replacement: (_whole, head, format) => `${head}${UNESCAPED_BACKSLASH}(?:${format})`,
    name: 'IllegalTokenText',
  },
  { pattern: NON_CONSTANT_FIELD_NAME, replacement: fieldNameModules, name: FIELD_RULE },
  { pattern: TODO_FORMAT, replacement: () => TODO_CASE, name: 'TodoFormat' },
  {
    pattern: new RegExp(TREE_WALKER, 'u'),
    replacement: () => `${TREE_WALKER}\n${scopedChecks()}`,
    name: 'TreeWalker',
  },
];

export function nitpickerCheckstyleConfig(bundled: string): string {
  const filtered = withoutModules(bundled, [...INLINE_CHECKSTYLE_FILTERS, ...FORMATTER_CONFLICTS]);
  return EDITS.reduce(replaced, filtered);
}

function checkstyleRuleModules(file: string): string {
  const text = readFileSync(path.join(GRADLE_DIRECTORY, 'rules', path.basename(file)), 'utf8');
  const modules = /<modules>([\s\S]*)<\/modules>/u.exec(text)?.[1];
  if (modules === undefined) {
    throw new Error(`nitpicker could not find <modules> in ${file}`);
  }
  return modules;
}

export function withGuardChecks(config: string, files: readonly string[]): string {
  if (!config.includes(TREE_WALKER)) {
    throw new Error('nitpicker could not find TreeWalker in google_checks.xml');
  }
  const modules = files.map((file) => checkstyleRuleModules(file)).join('\n');
  return config
    .replace(CHECKER, (checker) => `${checker}\n  ${GOES_ON}`)
    .replace(TREE_WALKER, () => `${TREE_WALKER}\n${modules}`);
}

export function formattingOf(javaStyle: unknown): Formatting {
  if (javaStyle === 'none') {
    return 'unformatted';
  }
  return javaStyle === 'spring' ? 'spring' : 'formatted';
}

export function suppressionsFile(formatting: Formatting): string {
  return SUPPRESSIONS[formatting];
}

function alwaysSuppressed(suppressions: string): RegExp[] {
  return [...suppressions.replaceAll(XML_COMMENT, '').matchAll(ALWAYS_SUPPRESSED)].map(
    (match) => new RegExp(textOf(match[1]), 'u'),
  );
}

function checkClass(name: string): string {
  const simple = name.slice(name.lastIndexOf('.') + 1);
  return simple.endsWith('Check') ? simple : `${simple}Check`;
}

function withCheckModules(config: string, keep: (module: string, name: string) => boolean): string {
  return config.replaceAll(LEAF_MODULE, (module: string, name: string) =>
    KEPT_MODULE.test(name) || keep(module, name) ? module : '',
  );
}

export function checkModules(config: string): string[] {
  return [...config.matchAll(LEAF_MODULE)]
    .filter(([, name]) => !KEPT_MODULE.test(String(name)))
    .map(([module]) => module);
}

export function withoutSuppressedChecks(config: string, suppressions: string): string {
  const checks = alwaysSuppressed(suppressions);
  return withCheckModules(config, (_module, name) =>
    checks.every((check) => !check.test(checkClass(name))),
  );
}

export function suppressionsText(formatting: Formatting): string {
  return readFileSync(SUPPRESSION_PATHS[formatting], 'utf8');
}

export function reportingCheckstyleConfig(config: string, formatting: Formatting): string {
  return withoutSuppressedChecks(config, suppressionsText(formatting));
}

export function withoutSuppressedIds(config: string, suppressions: string): string {
  const ids = [...suppressions.replaceAll(XML_COMMENT, '').matchAll(ALWAYS_SUPPRESSED_ID)];
  return withCheckModules(config, (module) =>
    ids.every(([, id]) => !module.includes(`<property name="id" value="${textOf(id)}"/>`)),
  );
}
