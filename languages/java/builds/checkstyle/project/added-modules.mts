import { childrenNamed, type XmlElement } from '../../../../../shared/ingest/report-records.mts';
import { valueOr } from '../../../../../shared/values/attempt/attempt.mts';
import { textOf } from '../../../../../shared/values/readers.mts';
import { simpleName } from '../../../adapters/tool-config/checkstyle/checkstyle-layers.mts';
import { isShippedModule } from './config-modules.mts';

export type AddedModule = {
  readonly name: string;
  readonly id?: string;
  readonly properties: Readonly<Record<string, string>>;
  readonly messages: Readonly<Record<string, string>>;
};

type Values = Readonly<Record<string, string>>;
type ValueTest = (value: string) => boolean;

const CLASSES =
  'Lower|Upper|ASCII|Alpha|Digit|Alnum|Punct|Graph|Print|Blank|Cntrl|XDigit|Space|javaLowerCase|javaUpperCase' +
  '|IsAlphabetic|IsLetter|IsDigit|(?:Is)?(?:L|Lu|Ll|Nd)|N';
const UNKNOWN_CLASS = new RegExp(String.raw`\\P|\\p(?!\{(?:${CLASSES})\})`, 'u');
const FOLDED_CLASS = /\(\?-?[ms]*i.*\\p\{(?:Is|java)?(?:Lower|Upper|L[ul]\})/u;
const EXPANSION_OR_LINE_BREAK = /\$\{|[\t\n\r]/u;
const JAVA_ONLY = /\\[1-9GhHkNRvVXZBc]|(?<!\\)[*+?}]\+|\(\?(?![-ism]+[:)]|[:=!>]|<[=!])/u;
const SEES_LINE_ENDS = /\\[sSnrRWDxucpP]|\\[aeft]-|\[\^|\(\?-?[im]*s/u;
const WORD_BOUNDARY = /\\b/u;
const TYPES = 'CLASS_DEF INTERFACE_DEF ENUM_DEF ANNOTATION_DEF RECORD_DEF';
const MEMBERS = 'METHOD_DEF VARIABLE_DEF CTOR_DEF ANNOTATION_FIELD_DEF';

function isSwitch(value: string): boolean {
  return /^(?:true|false)$/u.test(value);
}

function isNumber(value: string): boolean {
  return /^-?\d{1,9}$/u.test(value);
}

function isText(value: string): boolean {
  return !EXPANSION_OR_LINE_BREAK.test(value);
}

function isPattern(value: string): boolean {
  return (
    isText(value) && ![JAVA_ONLY, UNKNOWN_CLASS, FOLDED_CLASS].some((unread) => unread.test(value))
  );
}

function isShortPattern(value: string): boolean {
  return isPattern(value) && !WORD_BOUNDARY.test(value);
}

function isNameList(value: string): boolean {
  return /^[\w$.\s,]*$/u.test(value);
}

function isScope(value: string): boolean {
  return /^(?:public|protected|package|private|anoninner)$/u.test(value);
}

function isMessage(value: string): boolean {
  return isText(value) && /^[^{}]*(?:\{\d\}[^{}]*)*$/u.test(value);
}

function tokensOf(names: string): ValueTest {
  const known = new Set(names.split(' '));
  return (value) => value.split(',').every((token) => known.has(token.trim()));
}

const SCOPES = { scope: isScope, excludeScope: isScope };
const PROPERTIES: Readonly<Record<string, Readonly<Record<string, ValueTest>>>> = {
  EmptyStatement: {},
  EqualsHashCode: {},
  RedundantImport: {},
  SimplifyBooleanExpression: {},
  SimplifyBooleanReturn: {},
  IllegalImport: {
    illegalPkgs: isShortPattern,
    illegalClasses: isShortPattern,
    illegalModules: isShortPattern,
    regexp: isSwitch,
  },
  JavadocStyle: {
    ...SCOPES,
    checkEmptyJavadoc: isSwitch,
    checkFirstSentence: isSwitch,
    checkHtml: isSwitch,
    endOfSentenceFormat: isShortPattern,
    tokens: tokensOf(`${TYPES} ${MEMBERS} ENUM_CONSTANT_DEF PACKAGE_DEF COMPACT_CTOR_DEF`),
  },
  JavadocType: {
    ...SCOPES,
    allowMissingParamTags: isSwitch,
    allowUnknownTags: isSwitch,
    allowedAnnotations: isNameList,
    authorFormat: isShortPattern,
    versionFormat: isShortPattern,
    tokens: tokensOf(TYPES),
  },
  LocalFinalVariableName: {
    format: isShortPattern,
    tokens: tokensOf('VARIABLE_DEF PARAMETER_DEF RESOURCE'),
  },
  RedundantModifier: {
    jdkVersion: (value) => /^(?:1\.)?\d{1,2}$/u.test(value),
    tokens: tokensOf(`${TYPES} ${MEMBERS} RESOURCE PATTERN_VARIABLE_DEF LITERAL_CATCH LAMBDA`),
  },
  Regexp: {
    format: isPattern,
    message: isText,
    illegalPattern: isSwitch,
    duplicateLimit: isNumber,
    errorLimit: isNumber,
    ignoreComments: isSwitch,
  },
  UnusedImports: { processJavadoc: isSwitch },
};
const ANY_MODULE: Readonly<Record<string, ValueTest>> = {
  id: isText,
  severity: (value) => /^(?:error|warning)$/u.test(value),
};

function namedValues(
  module: XmlElement,
  child: string,
  name: string,
): Record<string, string> | undefined {
  const children = childrenNamed(module, child);
  const values = Object.fromEntries(
    children.map(({ attrs }) => [textOf(attrs[name]), textOf(attrs['value'])]),
  );
  return Object.keys(values).length === children.length ? values : undefined;
}

function hasOnlyValues({ children }: XmlElement): boolean {
  return children.every(({ name }) => name === 'property' || name === 'message');
}

function areReadable(name: string, given: Values, messages: Values): boolean {
  const known = PROPERTIES[name];
  const tests = { ...ANY_MODULE, ...known };
  return (
    known !== undefined &&
    Object.entries(given).every(([property, value]) => tests[property]?.(value) === true) &&
    Object.values(messages).every(isMessage)
  );
}

/**
 * What the engine's `CheckstyleAdded` rule is told of a module, or undefined for one it lacks or one with a property,
 * value or message it may read differently.
 */
export function addedModule(module: XmlElement): AddedModule | undefined {
  const name = simpleName(module);
  const given = namedValues(module, 'property', 'name');
  const messages = namedValues(module, 'message', 'key');
  if (given === undefined || messages === undefined || !isShippedModule(module)) {
    return undefined;
  }
  const { id, severity: _severity, ...properties } = given;
  const isRead = hasOnlyValues(module) && areReadable(name, given, messages);
  return isRead ? { name, ...(id !== undefined && { id }), properties, messages } : undefined;
}

function mayMatchEmptyText(format: string): boolean {
  return valueOr(() => {
    const written = new RegExp(format.replace(/^\(\?[-ism]+\)/u, ''), 'u');
    return new RegExp(`^(?:${written.source})$`, 'u').test('');
  }, true);
}

/**
 * Whether a module may find something else in a file with `\r` line ends than in the text the engine reads, where
 * every line ends with `\n`: Java also matches an empty text between `\r` and `\n`.
 */
export function seesLineEnds({ name, properties }: AddedModule): boolean {
  const format = properties['format'] ?? '^$';
  return name === 'Regexp' && (SEES_LINE_ENDS.test(format) || mayMatchEmptyText(format));
}
