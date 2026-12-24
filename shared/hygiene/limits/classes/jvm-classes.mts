import { isEnumField } from '../scanning/enum-names.mts';
import { fieldFacts } from './field-facts.mts';
import { closingIndex, lineAt, splitTopLevel, topLevelText } from '../scanning/scan.mts';
import {
  classesIn,
  declarationPattern,
  classFacts,
  scanDeclarations,
  trailingAnnotations,
} from './declarations.mts';
import type {
  ClassRecord,
  DeclaredField,
  Fact,
  LocatedField,
  ParsedArguments,
} from '../fact-types.mts';
import { textOf } from '../../../values/readers.mts';

const JVM_FILE = /\.(?:java|kt)$/u;
const CLASS = /(?<![.\w])(?:class|record)\s+(\w+)/gu;
const HEADER = /[^{\n]*(?:\n[ \t]*(?:extends|implements|permits|:|,|where)[^{\n]*)*/uy;
const PARENT = /(?:\bextends\s+|:\s*)([\w.]+)/u;
const JAVA_MODIFIERS = /private|protected|public|static|final|transient|volatile/u;
const KOTLIN_MODIFIERS = /private|protected|public|override|open|lateinit|internal/u;
const JAVA_FIELD = declarationPattern(
  JAVA_MODIFIERS,
  String.raw`(?<type>[\w.]+(?:<[^;=(){}]*>)?(?:\[\])?)\s+(?<name>\w+)\s*(?:=|;)`,
);
const KOTLIN_FIELD = declarationPattern(
  KOTLIN_MODIFIERS,
  String.raw`(?:val|var)\s+(?<name>\w+)\s*:\s*(?<type>[\w.]+)`,
);
const RECORD_PARAM = /(?<type>[\w.]+(?:<[^,]*>)?(?:\[\])?)\s+(?<name>\w+)\s*$/uy;
const STORED = new Set(['Entity', 'MappedSuperclass']);
const TEXT_TYPE = /^(?:String|CharSequence)$/u;

export function isJvmFile(file: string): boolean {
  return JVM_FILE.test(file);
}

type ConstructorSpan = {
  readonly open: number;
  readonly end: number;
  readonly parameters: string;
};

function constructorSpan(text: string, nameEnd: number): ConstructorSpan {
  const open = text[nameEnd] === '<' ? text.indexOf('>', nameEnd) + 1 : nameEnd;
  if (text[open] !== '(') {
    return { open, end: open - 1, parameters: '' };
  }
  const end = closingIndex(text, open);
  return { open, end, parameters: text.slice(open + 1, end) };
}

function bodyFieldsAt(text: string, open: number, pattern: RegExp): DeclaredField[] {
  if (text[open] !== '{') {
    return [];
  }
  const body = text.slice(open + 1, closingIndex(text, open));
  return scanDeclarations(topLevelText(body), pattern, lineAt(text, open + 1));
}

function parentName(header: string): string | undefined {
  return PARENT.exec(header)?.[1]?.split('.').at(-1);
}

function classAt(file: string, text: string, match: RegExpExecArray): ClassRecord {
  const { open, end, parameters } = constructorSpan(text, match.index + match[0].length);
  HEADER.lastIndex = end + 1;
  const header = textOf(HEADER.exec(text)?.[0]);
  const bodyOpen = HEADER.lastIndex;
  const kotlin = file.endsWith('.kt');
  const annotations = trailingAnnotations(text, match.index);
  const parameterFields = splitTopLevel(parameters).flatMap(({ text: part, offset }) =>
    scanDeclarations(part, kotlin ? KOTLIN_FIELD : RECORD_PARAM, lineAt(text, open + 1 + offset)),
  );
  const bodyFields = bodyFieldsAt(text, bodyOpen, kotlin ? KOTLIN_FIELD : JAVA_FIELD);
  return {
    name: textOf(match[1]),
    file,
    parent: parentName(header),
    annotations,
    fields: [...parameterFields, ...bodyFields].map((field) => ({
      ...field,
      type: field.type.replace('?', ''),
    })),
  };
}

export function jvmClasses(file: string, source: string): ClassRecord[] {
  return classesIn({ file, source, pattern: CLASS, build: classAt });
}

function tableOf(entity: ClassRecord): string | undefined {
  const name = entity.annotations
    .find(({ name: label }) => label === 'Table')
    ?.args.named.get('name');
  return typeof name === 'string' ? name : undefined;
}

function isBoundedColumn(field: LocatedField, column: ParsedArguments): boolean {
  const readOnly =
    column.named.get('insertable') === false || column.named.get('updatable') === false;
  const lob = field.annotations.some(({ name }) => name === 'Lob');
  return !readOnly && !lob && !column.named.has('columnDefinition') && TEXT_TYPE.test(field.type);
}

function fieldFactsOf(
  entity: ClassRecord,
  field: LocatedField,
  enums: ReadonlySet<string>,
): Fact[] {
  const column = field.annotations.find(({ name }) => name === 'Column')?.args;
  const length = column?.named.get('length');
  const columnName = column?.named.get('name');
  return fieldFacts({
    entity,
    field,
    table: tableOf(entity),
    style: 'jvm',
    enumerated: isEnumField(field, enums),
    stored: entity.annotations.some(({ name }) => STORED.has(name)),
    columnName: typeof columnName === 'string' ? columnName : undefined,
    width:
      column !== undefined && typeof length === 'number' && isBoundedColumn(field, column)
        ? length
        : undefined,
  });
}

export function jvmFacts(
  classes: readonly ClassRecord[],
  enums: ReadonlySet<string> = new Set(),
): Fact[] {
  return classFacts(classes, enums, fieldFactsOf);
}
