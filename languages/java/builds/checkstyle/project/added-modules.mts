import { childrenNamed, type XmlElement } from '../../../../../shared/ingest/report-records.mts';
import { textOf } from '../../../../../shared/values/readers.mts';
import { simpleName } from '../../../adapters/tool-config/checkstyle/checkstyle-layers.mts';
import { isShippedModule } from './config-modules.mts';

export type AddedModule = {
  readonly name: string;
  readonly id?: string;
  readonly properties: Readonly<Record<string, string>>;
  readonly messages: Readonly<Record<string, string>>;
};

type ValueTest = (value: string) => boolean;

const EXPANSION = /\$\{/u;
const JAVA_ONLY = /\\[1-9GhHkNRvVXZB]|(?<!\\)[*+?}]\+|\(\?(?![-ism]+[:)]|[:=!>]|<[=!])/u;
const SEES_LINE_ENDS = /\\[sSnrRWDxucpP]|\[\^|\(\?-?[im]*s/u;
const TYPES = 'CLASS_DEF INTERFACE_DEF ENUM_DEF ANNOTATION_DEF RECORD_DEF';
const MEMBERS = 'METHOD_DEF VARIABLE_DEF CTOR_DEF ANNOTATION_FIELD_DEF';
const isSwitch: ValueTest = (value) => /^(?:true|false)$/u.test(value);
const isNumber: ValueTest = (value) => /^-?\d{1,9}$/u.test(value);
const isText: ValueTest = (value) => !EXPANSION.test(value);
const isPattern: ValueTest = (value) => isText(value) && !JAVA_ONLY.test(value);
const isNameList: ValueTest = (value) => /^[\w$.\s,]*$/u.test(value);
const isScope: ValueTest = (value) =>
  /^(?:public|protected|package|private|anoninner)$/u.test(value);
const isMessage: ValueTest = (value) => /^[^{}]*(?:\{\d\}[^{}]*)*$/u.test(value);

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
    illegalPkgs: isPattern,
    illegalClasses: isPattern,
    illegalModules: isPattern,
    regexp: isSwitch,
  },
  JavadocStyle: {
    ...SCOPES,
    checkEmptyJavadoc: isSwitch,
    checkFirstSentence: isSwitch,
    checkHtml: isSwitch,
    endOfSentenceFormat: isPattern,
    tokens: tokensOf(`${TYPES} ${MEMBERS} ENUM_CONSTANT_DEF PACKAGE_DEF COMPACT_CTOR_DEF`),
  },
  JavadocType: {
    ...SCOPES,
    allowMissingParamTags: isSwitch,
    allowUnknownTags: isSwitch,
    allowedAnnotations: isNameList,
    authorFormat: isPattern,
    versionFormat: isPattern,
    tokens: tokensOf(TYPES),
  },
  LocalFinalVariableName: {
    format: isPattern,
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

/**
 * What the engine's `CheckstyleAdded` rule is told of a module, or undefined for one it lacks or one with a property,
 * value or message it may read differently.
 */
export function addedModule(module: XmlElement): AddedModule | undefined {
  const name = simpleName(module);
  const known = PROPERTIES[name];
  const given = namedValues(module, 'property', 'name');
  const messages = namedValues(module, 'message', 'key');
  if (
    known === undefined ||
    given === undefined ||
    messages === undefined ||
    !isShippedModule(module) ||
    !module.children.every((child) => child.name === 'property' || child.name === 'message')
  ) {
    return undefined;
  }
  const tests = { ...ANY_MODULE, ...known };
  const isReadable =
    Object.entries(given).every(([property, value]) => tests[property]?.(value) === true) &&
    Object.values(messages).every(isMessage);
  const { id, severity: _severity, ...properties } = given;
  return isReadable ? { name, ...(id !== undefined && { id }), properties, messages } : undefined;
}

/**
 * Whether a module may find something else in a file with `\r` line ends than in the text the engine reads, where
 * every line ends with `\n`.
 */
export function seesLineEnds({ name, properties }: AddedModule): boolean {
  return name === 'Regexp' && SEES_LINE_ENDS.test(textOf(properties['format']));
}
