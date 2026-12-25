import type { Member, OutlineType } from '../../../../source/frames/java-members.mts';
import { lineText, offsetOfLine } from '../../source-facts/java-model.mts';
import {
  annotationsOf,
  bodyStart,
  lombokTouches,
  memberHeader,
  type Names,
} from '../java-type-names.mts';
import { escapeRegExp } from '../../../../../../shared/paths/glob.mts';
import { INERT } from './startup-fields.mts';

type JavaFile = {
  readonly clean: string;
  readonly names: Names;
  readonly types: readonly OutlineType[];
};
type Site = { readonly type: OutlineType; readonly line: number };

const WRITE = /^\s*(?:([\w$]+)\s*\.\s*)?([\w$]+)\s*(?:[-+*/%&|^]?=(?!=)|\+\+|--)/u;
const ASSIGNED = /^\s*(?:[\w$]+\s*\.\s*)?[\w$]+\s*=(?!=)([^;]+);\s*$/u;
const SPACE_AROUND_MARK = /(?<!\s)\s*([.(])\s*/gu;
const STRING = /"(?:[^"\\\r\n]|\\.)*"/gu;
const CONFIG_READ = new RegExp(
  [
    String.raw`(?<![\w$.])(?:System\.(?:getProperty|getenv)`,
    String.raw`|Boolean\.getBoolean|Integer\.getInteger`,
    String.raw`|(?:play\.)?Play\.configuration\.getProperty)\(""`,
  ].join(''),
  'gu',
);
const PURE_CALL = new RegExp(
  [
    String.raw`(?<![\w$.])(?:Boolean|Integer|Short|Byte|Float|Double|Long)\.(?:parse\w+|valueOf)(?=\()`,
    String.raw`|\.(?:trim|isEmpty|equals|equalsIgnoreCase)(?=\()`,
  ].join(''),
  'gu',
);
const PLAIN = /^(?:[\s(),.!?:&|<>=+*\d"-]|\b(?:null|true|false)\b)*$/u;
const WHOLE_VALUES = new Set([
  ...['boolean', 'byte', 'short', 'char', 'int', 'float'],
  ...['String', 'Boolean', 'Byte', 'Short', 'Character', 'Integer', 'Long', 'Float', 'Double'],
]);
const SETS_PROPERTY = /\bset(?:Property|Properties)\s*\(/u;
const TYPE_WORD = -2;
const REFLECTS = /\b(?:getDeclaredConstructors?|newInstance)\s*\(|\bnew\s+@/u;

function writtenField({ clean }: JavaFile, { type, line }: Site): Member | undefined {
  const [, owner, name] = WRITE.exec(lineText(clean, line)) ?? [];
  return owner === undefined || owner === type.name
    ? type.members.find(
        (member) => member.kind === 'field' && member.isStatic && member.name === name,
      )
    : undefined;
}

function writesTo(clean: string, field: Member): RegExpExecArray[] {
  const name = escapeRegExp(String(field.name));
  const written = new RegExp(
    [
      String.raw`(?<![\w$])${name}[\s)]*(?:(?:[-+*/%&|^]|<<|>>>?)?=(?!=)|\+\+|--)`,
      String.raw`(?:\+\+|--)[\s(]*(?:[\w$]+\s*\.\s*)*${name}(?![\w$])`,
    ].join('|'),
    'gu',
  );
  return [...clean.matchAll(written)];
}

function readsOnlyConfiguration(written: string): boolean {
  const value = written.replaceAll(STRING, '""').replaceAll(SPACE_AROUND_MARK, '$1');
  const rest = value.replaceAll(CONFIG_READ, '(""').replaceAll(PURE_CALL, '');
  return rest.length < value.length && value.search(CONFIG_READ) !== -1 && PLAIN.test(rest);
}

function isWholeValue(header: string): boolean {
  const words = header.replace(';', '').trim().split(/\s+/u);
  return WHOLE_VALUES.has(String(words.at(TYPE_WORD)));
}

function isPlainlyDeclared({ clean, names }: JavaFile, type: OutlineType, member: Member): boolean {
  return (
    annotationsOf(memberHeader(clean, member), names).every(({ simple }) => INERT.has(simple)) &&
    !lombokTouches(clean, names, type)
  );
}

export function writesOwnStatic(file: JavaFile, site: Site): boolean {
  return writtenField(file, site) !== undefined;
}

function takesOnlyWrites(file: JavaFile, type: OutlineType, field: Member): boolean {
  const { clean } = file;
  const header = memberHeader(clean, field);
  return (
    /\bprivate\b/u.test(header) &&
    !header.includes(',') &&
    isWholeValue(header) &&
    !SETS_PROPERTY.test(clean) &&
    isPlainlyDeclared(file, type, field) &&
    bodyStart(clean, field) === field.end
  );
}

export function writesConfiguredValue(file: JavaFile, text: string, site: Site): boolean {
  const { clean } = file;
  const field = writtenField(file, site);
  const line = lineText(clean, site.line);
  const value = ASSIGNED.exec(line)?.[1];
  if (field === undefined || value === undefined) {
    return false;
  }
  const from = offsetOfLine(clean, site.line) + line.indexOf(value, line.indexOf('='));
  const spelled = writesTo(clean, field).map(({ index }) =>
    text.slice(index, clean.indexOf(';', index)).replaceAll(/\s+/gu, ''),
  );
  return (
    readsOnlyConfiguration(text.slice(from, from + value.length)) &&
    takesOnlyWrites(file, site.type, field) &&
    new Set(spelled).size === 1
  );
}

export function isMadeOnlyBy(
  file: JavaFile,
  type: OutlineType,
  inInitializer: (offset: number) => boolean,
): boolean {
  const { clean, types } = file;
  const constructors = type.members.filter((member) => member.kind === 'constructor');
  const name = escapeRegExp(type.name);
  const named = new RegExp(
    [
      String.raw`(?<how>\bnew|\bextends)\s+(?:[\w$]+\s*\.\s*)*${name}(?![\w$])`,
      String.raw`(?<![\w$])${name}\s*(?:<[^<>:]*>)?\s*::`,
    ].join('|'),
    'gu',
  );
  const uses = [...clean.matchAll(named)];
  return (
    type.kind === 'class' &&
    types.filter((other) => other.name === type.name).length === 1 &&
    constructors.length > 0 &&
    constructors.every(
      (member) =>
        /\bprivate\b/u.test(memberHeader(clean, member)) && isPlainlyDeclared(file, type, member),
    ) &&
    uses.length > 0 &&
    uses.every(({ index, groups }) => groups?.['how'] === 'new' && inInitializer(index)) &&
    !REFLECTS.test(clean)
  );
}
