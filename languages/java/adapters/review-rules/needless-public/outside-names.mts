import { lastOf } from '../../../../../shared/lists/lists.mts';
import { firstGroups } from '../../../../../shared/lists/match-pairs.mts';
import { packageOf } from '../java-sources.mts';
import type { ProjectText } from '../project-texts.mts';
import { wordsIn, type TypeName } from '../whole-build/public-declarations.mts';

const DOTTED = /[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)+/gu;
const WILDCARD = /^\s*import\s+(?:static\s+)?([\w$.]+)\.\*/gmu;
export const LITERAL = /"((?:\\.|[^"\\\n])*)"/gu;
const CLASS_LITERAL = /([A-Za-z_$][\w$]*)(?:\.class|::class)(?![\w$])/gu;

function prefixesOf(dotted: string): string[] {
  const parts = dotted.split('.');
  return parts.map((_, index) => parts.slice(0, index + 1).join('.'));
}

type TypeNames = {
  readonly byClass: ReadonlyMap<string, TypeName>;
  readonly bySimple: ReadonlyMap<string, readonly TypeName[]>;
  readonly byPackage: ReadonlyMap<string, readonly TypeName[]>;
  readonly byPrefix: ReadonlyMap<string, readonly TypeName[]>;
};

function namesOf(byClass: ReadonlyMap<string, TypeName>): TypeNames {
  const byPackage = Map.groupBy(byClass.values(), ({ packageName }) => packageName);
  const prefixed = [...byPackage].flatMap(([packageName, types]) =>
    packageName === ''
      ? []
      : prefixesOf(packageName).map((prefix) => ({ prefix: `${prefix}.`, types })),
  );
  const byPrefix = Map.groupBy(prefixed, ({ prefix }) => prefix);
  return {
    byClass,
    bySimple: Map.groupBy(byClass.values(), ({ simpleName }) => simpleName),
    byPackage,
    byPrefix: new Map(
      [...byPrefix].map(([prefix, found]) => [prefix, found.flatMap(({ types }) => types)]),
    ),
  };
}

function listed(
  types: ReadonlyMap<string, readonly TypeName[]>,
  keys: Iterable<string>,
): TypeName[] {
  return [...keys].flatMap((key) => types.get(key) ?? []);
}

function namedInCode(
  { named, code }: { readonly named: string; readonly code: string },
  types: TypeNames,
): string[] {
  const own = packageOf(code);
  const spelled = (code.match(DOTTED) ?? []).flatMap(prefixesOf);
  const imported = new Set(firstGroups(code, WILDCARD));
  imported.delete(own);
  const words = new Set(imported.size === 0 ? [] : wordsIn(code));
  const literals = [...new Set(firstGroups(named, LITERAL))];
  const handedOut = new Set([
    ...firstGroups(code, CLASS_LITERAL),
    ...literals.map((literal) => lastOf(literal.split('.'), literal)),
  ]);
  const spelledInText = literals.flatMap((literal) =>
    (literal.match(DOTTED) ?? []).flatMap(prefixesOf),
  );
  return [
    ...listed(types.bySimple, handedOut),
    ...listed(types.byPackage, literals),
    ...listed(types.byPrefix, literals),
    ...listed(types.byPackage, imported).filter(({ simpleName }) => words.has(simpleName)),
  ]
    .map(({ className }) => className)
    .concat(spelledInText.filter((name) => types.byClass.has(name)))
    .concat(spelled.filter((name) => (types.byClass.get(name)?.packageName ?? own) !== own));
}

export function namedOutside(
  texts: readonly ProjectText[],
  types: ReadonlyMap<string, TypeName>,
): Set<string> {
  const names = namesOf(types);
  const resourceWords = new Set(
    texts.flatMap(({ code, named }) => (code === undefined ? wordsIn(named) : [])),
  );
  const found = new Set(
    texts.flatMap(({ code, named }) =>
      code === undefined ? [] : namedInCode({ named, code }, names),
    ),
  );
  for (const { className, simpleName } of types.values()) {
    if (resourceWords.has(simpleName)) {
      found.add(className);
    }
  }
  return found;
}
