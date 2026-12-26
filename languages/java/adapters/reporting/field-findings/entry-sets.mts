import { present } from '../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import { escapeRegExp } from '../../../../../shared/paths/glob.mts';
import type { Finding } from '../source-facts/finding-view.mts';
import { classAt, lastCode, lineText, type JavaSource } from '../source-facts/java-model.mts';
import type { SourceIndex } from '../source-facts/source-index.mts';

const ENTRY_SET_OF = /(?:([\w$\])]+)\s*\.\s*)?([A-Za-z_$][\w$]*)\s*\.\s*entrySet\s*\(/gu;
const DISTINCT =
  /^\s*new\s+(?:java\.util\.(?:concurrent\.)?)?(?:HashMap|LinkedHashMap|TreeMap|ConcurrentHashMap)\b/u;
const LOMBOK_WRITES =
  /@\s*(?:lombok\s*\.\s*)?(?:Data|Setter|Builder|SuperBuilder|AllArgsConstructor|RequiredArgsConstructor)\b/u;

function declaredOnce(clean: string, name: string): boolean {
  const declared = new RegExp(
    String.raw`(?<![.\w$])(?!return\b)[\w$]*[\w$>\]]\s+${escapeRegExp(name)}\s*(?=[=;,):])`,
    'gu',
  );
  return [...clean.matchAll(declared)].length === 1;
}

function distinctField(source: JavaSource, offset: number, name: string): boolean {
  const owner = classAt(source, offset);
  const field = owner?.members.find((member) => member.kind === 'field' && member.name === name);
  if (field === undefined || !/\bprivate\b/u.test(field.header)) {
    return false;
  }
  const assigned = new RegExp(String.raw`(?<![\w$])${escapeRegExp(name)}\s*=(?!=)`, 'gu');
  const values = [...source.clean.matchAll(assigned)].map((match) =>
    source.clean.slice(match.index + match[0].length),
  );
  return (
    declaredOnce(source.clean, name) &&
    values.length > 0 &&
    values.every((value) => DISTINCT.test(value))
  );
}

/** Whether every entry set a line copies belongs to a private field that only ever holds a map whose
 * iterators give each entry its own object. */
export function distinctEntries(finding: Finding, index: SourceIndex): boolean {
  const source = typeof finding.path === 'string' ? index.source(finding.path) : undefined;
  const line = finding.location?.line;
  if (source === undefined || typeof line !== 'number' || LOMBOK_WRITES.test(source.clean)) {
    return false;
  }
  const copied = [...lineText(source.clean, line).matchAll(ENTRY_SET_OF)];
  const offset = lastCode(source.clean, line);
  return (
    copied.length > 0 &&
    copied.every(
      ([, holder, name]) =>
        (holder === undefined || holder === 'this') && distinctField(source, offset, present(name)),
    )
  );
}
