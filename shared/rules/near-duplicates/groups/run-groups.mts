import { compareText } from '../../../near-duplicates/tree/keys.mts';
import { present } from '../../../near-duplicates/tree/nodes.mts';
import type { CopyGroup, NearMatch, NearSide, RunPlace } from '../near-types.mts';
import { unitIdOf } from '../unit-id.mts';
import { SAME_FORM, holesFromFirst, joinedForm, placesOf, type SharedForm } from './places.mts';

type Links = Map<string, Map<string, NearMatch>>;
type RunGroup = CopyGroup & { readonly runs: readonly RunPlace[] };
type Family = { form: SharedForm; readonly keys: Set<string>; readonly matches: NearMatch[] };

function runPlace({ finding }: NearMatch, side: NearSide): RunPlace {
  return { unit: side, run: present(present(finding.run)[side.side]) };
}

function keyOf({ unit, run }: RunPlace): string {
  return `${unitIdOf(unit)} ${String(run.start)}-${String(run.end)}`;
}

function linksOf(links: Links, key: string): Map<string, NearMatch> {
  const known = links.get(key) ?? new Map<string, NearMatch>();
  links.set(key, known);
  return known;
}

function linkedPlaces(matches: readonly NearMatch[]): {
  readonly places: ReadonlyMap<string, RunPlace>;
  readonly links: Links;
} {
  const places = new Map<string, RunPlace>();
  const links: Links = new Map();
  for (const match of matches) {
    const [here, other] = match.pair.map((side) => runPlace(match, side));
    const [left, right] = [present(here), present(other)];
    places.set(keyOf(left), left).set(keyOf(right), right);
    linksOf(links, keyOf(left)).set(keyOf(right), match);
    linksOf(links, keyOf(right)).set(keyOf(left), match);
  }
  return { places, links };
}

function growFrom(key: string, family: Family, links: Links): void {
  const linked = [...linksOf(links, key)].filter(([other]) => !family.keys.has(other));
  for (const [other, match] of linked.toSorted(([a], [b]) => compareText(a, b))) {
    const joined = joinedForm(family.form, placesOf(match));
    if (joined !== undefined) {
      family.form = joined;
      family.keys.add(other);
      family.matches.push(match);
    }
  }
}

function familyFrom(first: string, links: Links): Family {
  const family = { form: SAME_FORM, keys: new Set([first]), matches: [] };
  for (const key of family.keys) {
    growFrom(key, family, links);
  }
  return family;
}

function unlinkFamily({ keys }: Family, links: Links): void {
  for (const linked of [...keys].map((key) => linksOf(links, key))) {
    for (const key of keys) {
      linked.delete(key);
    }
  }
}

function familiesFrom(first: string, links: Links): Family[] {
  const linked = linksOf(links, first);
  const families: Family[] = [];
  for (const other of [...linked.keys()].sort(compareText)) {
    if (linked.has(other)) {
      const family = familyFrom(first, links);
      unlinkFamily(family, links);
      families.push(family);
    }
  }
  return families;
}

function groupOf(family: Family, places: ReadonlyMap<string, RunPlace>): RunGroup {
  const runs = [...family.keys].sort(compareText).map((key) => present(places.get(key)));
  const { matches } = family;
  return {
    units: runs.map(({ unit }) => unitIdOf(unit)),
    matches,
    parameters: matches.flatMap(holesFromFirst),
    runs,
  };
}

function joined(group: RunGroup, other: RunGroup): RunGroup {
  return {
    units: group.units,
    matches: [...group.matches, ...other.matches],
    parameters: [...group.parameters, ...other.parameters],
    runs: [...group.runs, ...other.runs],
  };
}

function withAllRuns(groups: readonly RunGroup[]): CopyGroup[] {
  const byUnits = new Map<string, RunGroup>();
  for (const group of groups) {
    const key = group.units.join('|');
    const known = byUnits.get(key);
    byUnits.set(key, known === undefined ? group : joined(known, group));
  }
  return [...byUnits.values()];
}

export function runGroups(matches: readonly NearMatch[]): CopyGroup[] {
  const { places, links } = linkedPlaces(matches);
  const groups = [...places.keys()]
    .sort(compareText)
    .flatMap((first) => familiesFrom(first, links).map((family) => groupOf(family, places)));
  return withAllRuns(groups);
}
