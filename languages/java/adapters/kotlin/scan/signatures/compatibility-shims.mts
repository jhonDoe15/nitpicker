import { present } from '../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import { COMPATIBILITY_SHIM } from '../../../../catalog/kotlin/rules/source-rule-names.mts';
import { closingIndex } from '../kotlin-source.mts';
import { hasModifier } from './declarations.mts';
import type { Scanned } from '../typed/scan-shapes.mts';

const DECLARATION_WINDOW = 400;
const DEPRECATED = /(?<![\w.])@(?:kotlin\.)?Deprecated\b/g;
const DECLARATION_KEYWORD = /\b(?:fun|val|var|class|interface|object|typealias|constructor)\b/;
const ALIAS = /(?<![\w.])typealias\s+([A-Z]\w*)\s*=\s*([A-Z]\w*)\s*$/gm;
const TYPE_DECLARATION = /(?<![\w.])(?:class|interface|object|typealias)\s+(\w+)/g;

const COMPATIBILITY_SHIM_MESSAGES = {
  [COMPATIBILITY_SHIM]:
    'Delete the deprecated declaration and change its callers to the replacement in the same change: `@Deprecated` and a second name for one type (`typealias Old = New`) keep two APIs alive.',
};

function annotatedDeclaration(code: string, match: RegExpExecArray) {
  let end = match.index + match[0].length;
  if (/^\s*\(/.test(code.slice(end))) {
    end = closingIndex(code, end + code.slice(end).indexOf('(')) + 1;
  }
  const rest = code.slice(end, end + DECLARATION_WINDOW);
  const keyword = DECLARATION_KEYWORD.exec(rest);
  return keyword === null ? rest : rest.slice(0, keyword.index);
}

function deprecations(code: string) {
  return [...code.matchAll(DEPRECATED)]
    .filter(
      (match) =>
        !(
          hasModifier(code, match.index, 'override') ||
          /\boverride\b/.test(annotatedDeclaration(code, match))
        ),
    )
    .map((match) => ({ rule: COMPATIBILITY_SHIM, offset: match.index, subject: '@Deprecated' }));
}

function aliases(code: string) {
  const declared = new Set([...code.matchAll(TYPE_DECLARATION)].map((match) => match[1]));
  return [...code.matchAll(ALIAS)]
    .filter(([, alias, target]) => alias !== target && declared.has(target))
    .map((match) => ({
      rule: COMPATIBILITY_SHIM,
      offset: match.index,
      subject: `typealias ${present(match[1])}`,
    }));
}

export function compatibilityShims(
  scanned: Scanned,
): { rule: string; offset: number; subject: string }[] {
  return [...deprecations(scanned.code), ...aliases(scanned.code)];
}

export const kotlinSourceRules = {
  messages: COMPATIBILITY_SHIM_MESSAGES,
  main: [compatibilityShims],
};
