import { namesIn } from '../named-anywhere.mts';
import type { ProjectText } from '../../project-texts.mts';

const HEADER = /\b(?:class|interface|enum|record|object)\s+([\w$]+)([^{;]*)/gu;
const ENDS_IN_DOLLAR = /[\w$.]*\$(?:"|%)|'\$'/u;

type Texts = readonly ProjectText[];

function heirsByParent(texts: Texts): Map<string, Set<string>> {
  const heirs = new Map<string, Set<string>>();
  for (const { named } of texts.filter(({ code }) => code !== undefined)) {
    for (const [, name = '', rest = ''] of named.matchAll(HEADER)) {
      for (const parent of namesIn(rest)) {
        heirs.set(parent, (heirs.get(parent) ?? new Set()).add(name));
      }
    }
  }
  return heirs;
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
