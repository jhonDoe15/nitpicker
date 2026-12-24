import type { Member, OutlineType } from '../../../../source/frames/java-members.mts';
import { lineText, offsetOfLine } from '../../source-facts/java-model.mts';
import { bodyStart, memberHeader } from '../java-type-names.mts';

type JavaFile = { readonly clean: string; readonly types: readonly OutlineType[] };
type Site = { readonly type: OutlineType; readonly line: number };

const WRITE = /^\s*(?:([\w$]+)\s*\.\s*)?([\w$]+)\s*(?:[-+*/%&|^]?=(?!=)|\+\+|--)/u;
const ASSIGNED = /^\s*(?:[\w$]+\s*\.\s*)?[\w$]+\s*=(?!=)([^;]+);\s*$/u;
const STRING = /"(?:[^"\\\r\n]|\\.)*"/gu;
const CONFIG_READ =
  /(?<![\w$.])(?:System\s*\.\s*(?:getProperty|getenv)|Boolean\s*\.\s*getBoolean|Integer\s*\.\s*getInteger|(?:play\.)?Play\s*\.\s*configuration\s*\.\s*getProperty)\s*\(\s*""/gu;
const PURE_CALL =
  /(?<![\w$.])(?:Boolean|Integer|Short|Byte|Float|Double|Long)\s*\.\s*(?:parse\w+|valueOf)(?=\s*\()|\.\s*(?:trim|isEmpty|equals|equalsIgnoreCase)(?=\s*\()/gu;
const PLAIN = /^(?:[\s(),.!?:&|<>=+*\d"-]|\b(?:null|true|false)\b)*$/u;
const WHOLE_VALUE =
  /(?<![\w$.<])(?:boolean|byte|short|char|int|float|String|Boolean|Byte|Short|Character|Integer|Long|Float|Double)\s+[\w$]+\s*;?\s*$/u;

function escaped(name: string): string {
  return name.replaceAll('$', String.raw`\$`);
}

function writtenField({ clean }: JavaFile, { type, line }: Site): Member | undefined {
  const [, owner, name] = WRITE.exec(lineText(clean, line)) ?? [];
  return owner === undefined || owner === type.name
    ? type.members.find(
        (member) => member.kind === 'field' && member.isStatic && member.name === name,
      )
    : undefined;
}

function writesTo(clean: string, field: Member): RegExpExecArray[] {
  const name = escaped(String(field.name));
  const written = new RegExp(
    String.raw`(?<![\w$])${name}\s*(?:(?:[-+*/%&|^]|<<|>>>?)?=(?!=)|\+\+|--)|(?:\+\+|--)\s*(?:[\w$]+\s*\.\s*)*${name}(?![\w$])`,
    'gu',
  );
  return [...clean.matchAll(written)];
}

function readsOnlyConfiguration(written: string): boolean {
  const value = written.replaceAll(STRING, '""');
  const rest = value.replaceAll(CONFIG_READ, '(""').replaceAll(PURE_CALL, '');
  return rest.length < value.length && value.search(CONFIG_READ) !== -1 && PLAIN.test(rest);
}

export function writesOwnStatic(file: JavaFile, site: Site): boolean {
  return writtenField(file, site) !== undefined;
}

export function writesConfiguredValue(file: JavaFile, text: string, site: Site): boolean {
  const { clean } = file;
  const field = writtenField(file, site);
  const start = offsetOfLine(clean, site.line);
  const line = lineText(clean, site.line);
  const value = ASSIGNED.exec(line)?.[1];
  if (field === undefined || value === undefined) {
    return false;
  }
  const from = start + line.indexOf(value, line.indexOf('='));
  const header = memberHeader(clean, field);
  const spelled = writesTo(clean, field).map(({ index }) =>
    text.slice(index, clean.indexOf(';', index)).replaceAll(/\s+/gu, ''),
  );
  return (
    readsOnlyConfiguration(text.slice(from, from + value.length)) &&
    /\bprivate\b/u.test(header) &&
    !header.includes(',') &&
    WHOLE_VALUE.test(header) &&
    bodyStart(clean, field) === field.end &&
    new Set(spelled).size === 1
  );
}

export function isMadeOnlyBy(
  { clean, types }: JavaFile,
  type: OutlineType,
  inInitializer: (offset: number) => boolean,
): boolean {
  const constructors = type.members.filter((member) => member.kind === 'constructor');
  const name = escaped(type.name);
  const qualified = String.raw`(?:[\w$]+\s*\.\s*)*${name}`;
  const made = [...clean.matchAll(new RegExp(String.raw`\bnew\s+${qualified}(?![\w$])`, 'gu'))];
  const elsewhere = new RegExp(
    String.raw`\bextends\s+${qualified}(?![\w$])|(?<![\w$])${name}\s*(?:<[^>]*>\s*)?::`,
    'u',
  );
  return (
    type.kind === 'class' &&
    types.filter((other) => other.name === type.name).length === 1 &&
    constructors.length > 0 &&
    constructors.every((member) => /\bprivate\b/u.test(memberHeader(clean, member))) &&
    made.length > 0 &&
    made.every(({ index }) => inInitializer(index)) &&
    !elsewhere.test(clean)
  );
}
