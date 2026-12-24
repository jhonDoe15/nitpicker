import { firstGroups } from '../../../../../shared/lists/match-pairs.mts';
import { packageOf } from '../java-sources.mts';
import type { ProjectText } from '../project-texts.mts';
import { wordsIn } from './public-declarations.mts';

export type TypeName = {
  readonly className: string;
  readonly packageName: string;
  readonly simpleName: string;
};

const DOTTED = /[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)+/gu;
const WILDCARD = /^\s*import\s+(?:static\s+)?([\w$.]+)\.\*/gmu;
const LITERAL = /"((?:\\.|[^"\\\n])*)"/gu;
const CLASS_LITERAL = /([A-Za-z_$][\w$]*)(?:\.class|::class)(?![\w$])/gu;

function prefixesOf(dotted: string): string[] {
  const parts = dotted.split('.');
  return parts.map((_, index) => parts.slice(0, index + 1).join('.'));
}

function composes(literal: string, packageName: string): boolean {
  const prefix = literal.endsWith('.') && literal.length > 1;
  return literal === packageName || (prefix && `${packageName}.`.startsWith(literal));
}

function namedInCode(
  { named, code }: { readonly named: string; readonly code: string },
  types: ReadonlyMap<string, TypeName>,
): string[] {
  const own = packageOf(code);
  const spelled = (code.match(DOTTED) ?? []).flatMap(prefixesOf);
  const imported = new Set(firstGroups(code, WILDCARD));
  const words = new Set(imported.size === 0 ? [] : wordsIn(code));
  const literals = firstGroups(named, LITERAL);
  const handedOut = new Set([
    ...firstGroups(code, CLASS_LITERAL),
    ...literals.map((literal) => literal.split('.').at(-1) ?? ''),
  ]);
  const spelledInText = new Set(
    literals.flatMap((literal) => (literal.match(DOTTED) ?? []).flatMap(prefixesOf)),
  );
  return [...types.values()]
    .filter(
      ({ className, packageName, simpleName }) =>
        handedOut.has(simpleName) ||
        spelledInText.has(className) ||
        literals.some((literal) => composes(literal, packageName)) ||
        (packageName !== own && imported.has(packageName) && words.has(simpleName)),
    )
    .map(({ className }) => className)
    .concat(spelled.filter((name) => types.has(name) && types.get(name)?.packageName !== own));
}

export function namedOutside(
  texts: readonly ProjectText[],
  types: ReadonlyMap<string, TypeName>,
): Set<string> {
  const resourceWords = new Set(
    texts.flatMap(({ code, named }) => (code === undefined ? wordsIn(named) : [])),
  );
  const found = new Set(
    texts.flatMap(({ code, named }) =>
      code === undefined ? [] : namedInCode({ named, code }, types),
    ),
  );
  for (const { className, simpleName } of types.values()) {
    if (resourceWords.has(simpleName)) {
      found.add(className);
    }
  }
  return found;
}
