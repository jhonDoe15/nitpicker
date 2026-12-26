import { compareText } from '../../../near-duplicates/tree/keys.mts';
import type { CopyGroup, NearMatch } from '../near-types.mts';
import {
  SAME_FORM,
  holesFromFirst,
  joinedForm,
  parametersOf,
  placesOf,
  type Place,
  type SharedForm,
} from './places.mts';
import { runGroups } from './run-groups.mts';

export type CopyCheck = (first: string, other: string) => NearMatch | undefined;

type Links = Map<string, Map<string, NearMatch>>;
type Copy = { readonly unit: string; readonly match: NearMatch; readonly isLinked: boolean };
type Places = ReadonlyMap<string, Place>;
type Family = { form: SharedForm; readonly copies: Copy[] };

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

function isEqual({ finding }: NearMatch): boolean {
  return finding.verdict === 'same';
}

function isPartial({ finding }: NearMatch): boolean {
  return finding.verdict === 'partial-run';
}

function isBetweenTwo({ finding }: NearMatch): boolean {
  return new Set(finding.units).size > 1;
}

function copiesOf(first: string, links: Links, copyOf: CopyCheck): Copy[] {
  function laterLinks(unit: string): [string, NearMatch][] {
    return [...linksOf(links, unit)].filter(([other]) => compareText(first, other) < 0);
  }
  const copies = laterLinks(first).map(([unit, match]) => ({ unit, match, isLinked: true }));
  const tried = new Set(copies.map(({ unit }) => unit));
  for (const copy of copies) {
    const untried = laterLinks(copy.unit).filter(([unit]) => !tried.has(unit));
    for (const [unit] of untried) {
      const match = copyOf(first, unit);
      tried.add(unit);
      copies.push(...(match === undefined ? [] : [{ unit, match, isLinked: false }]));
    }
  }
  return copies;
}

function byDifferences(left: Copy, right: Copy): number {
  return (
    Number(isEqual(left.match)) - Number(isEqual(right.match)) || compareText(left.unit, right.unit)
  );
}

function joins(family: Family, copy: Copy, places: Places): boolean {
  const form = joinedForm(family.form, places);
  if (form === undefined) {
    return false;
  }
  family.form = form;
  family.copies.push(copy);
  return true;
}

function familiesOf(copies: readonly Copy[]): Family[] {
  const families: Family[] = [];
  for (const copy of copies.toSorted(byDifferences)) {
    const places = placesOf(copy.match);
    if (!families.some((family) => joins(family, copy, places))) {
      const family = { form: SAME_FORM, copies: [] };
      joins(family, copy, places);
      families.push(family);
    }
  }
  return families.filter((family) => family.copies.some(({ isLinked }) => isLinked));
}

function unlinkFrom(linked: Map<string, NearMatch>, units: readonly string[]): void {
  for (const unit of units) {
    linked.delete(unit);
  }
}

function unlinkCopies(families: readonly Family[], links: Links): void {
  const equal = families.flatMap(({ copies }) => copies.filter(({ match }) => isEqual(match)));
  for (const { copies } of families) {
    const units = [...copies, ...equal].map(({ unit }) => unit);
    for (const unit of units) {
      unlinkFrom(linksOf(links, unit), units);
    }
  }
}

function groupOf(first: string, { form, copies }: Family): CopyGroup {
  const [only, ...others] = copies;
  return {
    units: [first, ...copies.map(({ unit }) => unit)].toSorted(compareText),
    matches: copies
      .toSorted((left, right) => compareText(left.unit, right.unit))
      .map(({ match }) => match),
    parameters:
      only !== undefined && others.length === 0 ? holesFromFirst(only.match) : parametersOf(form),
  };
}

function pairGroup(match: NearMatch): CopyGroup {
  return {
    units: match.finding.units.toSorted(compareText),
    matches: [match],
    parameters: holesFromFirst(match),
  };
}

export function copyGroups(matches: readonly NearMatch[], copyOf: CopyCheck): CopyGroup[] {
  const links: Links = new Map();
  const whole = matches.filter((match) => !isPartial(match));
  for (const match of whole.filter(isBetweenTwo)) {
    link(links, match);
  }
  const groups = [
    ...runGroups(matches.filter(isPartial)),
    ...whole.filter((match) => !isBetweenTwo(match)).map(pairGroup),
  ];
  for (const first of [...links.keys()].sort(compareText)) {
    const families = familiesOf(copiesOf(first, links, copyOf));
    unlinkCopies(families, links);
    for (const family of families) {
      groups.push(groupOf(first, family));
    }
  }
  return groups.toSorted((left, right) => compareText(left.units.join('|'), right.units.join('|')));
}
