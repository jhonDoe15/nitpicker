import { firstGroups } from '../../../../../../shared/lists/match-pairs.mts';
import { namesIn } from '../named-anywhere.mts';
import type { ProjectText } from '../../project-texts.mts';

const HEADER = /\b(?:class|interface|enum|record|object)\s+([\w$]+)([^{;]*)/gu;
const ENDS_IN_DOLLAR = /[\w$.]*\$(?:"|%)|'\$'/u;
const LISTED = String.raw`(?:get(?:Declared)?Classes|get(?:PermittedSubclasses|NestMembers))`;
const LISTS_NESTED = new RegExp(
  String.raw`\.\s*${LISTED}\s*\(\s*\)|::\s*${LISTED}\b|\.\s*(?:declared|nested)Classes\b`,
  'u',
);
const LISTS_NESTED_OF_OBJECT = new RegExp(
  String.raw`\bgetClass\s*\(\s*\)\s*\.\s*${LISTED}\s*\(|\bjavaClass\s*\.\s*declaredClasses\b`,
  'u',
);
const LOGGER = /\bgetLog(?:ger)?\s*\(\s*[\w$.]+\s*\.\s*class\s*\)/gu;
const CLASS_LITERAL = /([\w$]+)\s*(?:\.|::)\s*class\b/gu;

type Texts = readonly ProjectText[];

function heirsByParent(texts: Texts): Map<string, Set<string>> {
  const pairs = texts
    .filter(({ code }) => code !== undefined)
    .flatMap(({ named }) => [...named.matchAll(HEADER)])
    .flatMap(([, name = '', rest = '']) => namesIn(rest).map((parent) => ({ parent, name })));
  return new Map(
    [...Map.groupBy(pairs, ({ parent }) => parent)].map(([parent, heirs]) => [
      parent,
      new Set(heirs.map(({ name }) => name)),
    ]),
  );
}

export function reachedThrough(texts: Texts): (outer: string) => ReadonlySet<string> {
  const heirs = heirsByParent(texts);
  return (outer) => {
    const found = new Set([outer]);
    for (const name of found) {
      for (const heir of heirs.get(name) ?? []) {
        found.add(heir);
      }
    }
    return found;
  };
}

export function outersPutTogether(texts: Texts): ReadonlySet<string> {
  return new Set(
    texts
      .filter(({ code, named }) => code !== undefined && ENDS_IN_DOLLAR.test(named))
      .flatMap(({ named }) => namesIn(named)),
  );
}

export function reachedByReflection(texts: Texts): (heirs: ReadonlySet<string>) => boolean {
  const codes = texts.flatMap(({ code }) => code ?? []);
  const callers = codes.filter((code) => LISTS_NESTED.test(code));
  if (callers.some((code) => LISTS_NESTED_OF_OBJECT.test(code))) {
    return () => true;
  }
  const names = new Set(
    callers.length === 0
      ? []
      : [
          ...callers.flatMap(namesIn),
          ...codes.flatMap((code) => firstGroups(code.replaceAll(LOGGER, ''), CLASS_LITERAL)),
        ],
  );
  return (heirs) => [...heirs].some((name) => names.has(name));
}
