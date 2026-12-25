import { compareText } from '../../../near-duplicates/tree/keys.mts';
import type { NearMatch } from '../near-types.mts';

export type CopyCheck = (first: string, other: string) => NearMatch | undefined;

type Links = Map<string, Map<string, NearMatch>>;

function linksOf(links: Links, unit: string): Map<string, NearMatch> {
  const known = links.get(unit) ?? new Map<string, NearMatch>();
  links.set(unit, known);
  return known;
}

function link(links: Links, match: NearMatch): void {
  const [left = '', right = ''] = match.finding.units;
  linksOf(links, left).set(right, match);
  linksOf(links, right).set(left, match);
}

function copiesOf(first: string, links: Links, copyOf: CopyCheck): Set<string> {
  function laterLinks(unit: string): string[] {
    return [...linksOf(links, unit).keys()].filter((other) => compareText(first, other) < 0);
  }
  const copies = new Set(laterLinks(first));
  const tried = new Set(copies);
  for (const copy of copies) {
    const untried = laterLinks(copy).filter((unit) => !tried.has(unit));
    for (const unit of untried) {
      tried.add(unit);
    }
    const found = untried.flatMap((unit) => {
      const match = copyOf(first, unit);
      return match === undefined ? [] : [{ unit, match }];
    });
    for (const { unit, match } of found) {
      copies.add(unit);
      link(links, match);
    }
  }
  return copies;
}

function unlinkEachOther(copies: ReadonlySet<string>, links: Links): void {
  for (const copy of copies) {
    const linked = linksOf(links, copy);
    for (const unit of [...linked.keys()].filter((other) => copies.has(other))) {
      linked.delete(unit);
    }
  }
}

function isEqual({ finding }: NearMatch): boolean {
  return finding.verdict === 'same' && new Set(finding.units).size > 1;
}

function pairKey({ finding }: NearMatch): string {
  return finding.units.toSorted(compareText).join('|');
}

export function oncePerCopy(matches: readonly NearMatch[], copyOf: CopyCheck): NearMatch[] {
  const links: Links = new Map();
  for (const match of matches.filter(isEqual)) {
    link(links, match);
  }
  for (const first of [...links.keys()].sort(compareText)) {
    unlinkEachOther(copiesOf(first, links, copyOf), links);
  }
  const kept = new Set([...links.values()].flatMap((linked) => [...linked.values()]));
  return [...matches.filter((match) => !isEqual(match)), ...kept].sort((left, right) =>
    compareText(pairKey(left), pairKey(right)),
  );
}
