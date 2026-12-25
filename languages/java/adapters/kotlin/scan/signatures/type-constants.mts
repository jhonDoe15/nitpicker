import { present } from '../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import { enclosingOpen } from '../kotlin-brackets.mts';
import { classBodies } from '../lifecycles/scopes/kotlin-scopes.mts';
import { escapeRegExp } from '../../../../../../shared/paths/glob.mts';

type TypeMember = { readonly types: readonly string[]; readonly name: string };

const TYPE_MEMBER = /^((?:[A-Z]\w*\s*\.\s*)+)([A-Za-z_]\w*)$/;
const COMPANION_HEADER = /\bcompanion\s+object\b[^{}]*$/;

export function typeMemberOf(expression: string): TypeMember | undefined {
  const match = TYPE_MEMBER.exec(expression);
  return match === null
    ? undefined
    : { types: present(present(match[1]).match(/\w+/g)), name: present(match[2]) };
}

function isOnlyMeaning(code: string, type: string): boolean {
  const name = escapeRegExp(type);
  const declared = code.match(
    new RegExp(String.raw`\b(?:class|interface|object|typealias)\s+${name}\b`, 'g'),
  );
  const other = new RegExp(
    [
      String.raw`^[ \t]*import\s+(?:[\w.]+\.${name}[ \t]*;?[ \t]*$|.*\bas\s+${name}\b)`,
      String.raw`\bva[lr]\s+${name}\b`,
      String.raw`[(,]\s*(?:vararg\s+)?${name}\s*:(?!:)`,
    ].join('|'),
    'm',
  );
  return declared?.length === 1 && !other.test(code);
}

function belongsTo(code: string, offset: number, typeOpen: number): boolean {
  const open = enclosingOpen(code, offset);
  return (
    open === typeOpen ||
    (COMPANION_HEADER.test(code.slice(0, Math.max(open, 0))) &&
      enclosingOpen(code, open) === typeOpen)
  );
}

export function declaresConstant(code: string, { types, name }: TypeMember): boolean {
  const owner = classBodies(code).find((body) => body.name === types.at(-1));
  return (
    owner !== undefined &&
    types.every((type) => isOnlyMeaning(code, type)) &&
    [...code.matchAll(new RegExp(String.raw`\bconst\s+val\s+${escapeRegExp(name)}\b`, 'g'))].some(
      ({ index }) => belongsTo(code, index, owner.open),
    )
  );
}
