import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';
import { present } from '../../../near-duplicates/tree/nodes.mts';
import { THRESHOLDS } from '../../../near-duplicates/thresholds/thresholds.mts';
import type { NearHole, NearMatch } from '../near-types.mts';

const UNCHANGED = '-';
const HOLE_KIND = /^\w+:/u;

export type Place = { readonly path: string; readonly hole: NearHole; readonly index: string };
type Shared = { readonly hole: NearHole; readonly uses: string };

export type SharedForm = {
  readonly size: number;
  readonly places: ReadonlyMap<string, Shared>;
};

export const SAME_FORM: SharedForm = { size: 0, places: new Map() };

function placeAt(node: TreeNode, path: string, holes: readonly NearHole[]): Place[] {
  if (node.kind !== 'hole') {
    return [];
  }
  const index = present(node.value).replace(HOLE_KIND, '');
  const hole = holes[Number(index)];
  return hole === undefined ? [] : [{ path, hole, index }];
}

export function holesFromFirst({ finding, pair }: NearMatch): NearHole[] {
  const isTurned = pair[1].side === 1;
  return finding.parameters.map(({ a, b, passable }) =>
    isTurned ? { a: b, b: a, passable } : { a, b, passable },
  );
}

export function placesOf(match: NearMatch): Map<string, Place> {
  const holes = holesFromFirst(match);
  const pending = [{ node: match.finding.template, path: '' }];
  for (const { node, path } of pending) {
    for (const [index, child] of node.children.entries()) {
      pending.push({ node: child, path: `${path}.${String(index)}` });
    }
  }
  const places = pending.flatMap(({ node, path }) => placeAt(node, path, holes));
  return new Map(places.map((place) => [place.path, place]));
}

function distinctUses({ places }: SharedForm): Map<string, NearHole> {
  return new Map([...places.values()].map(({ uses, hole }) => [uses, hole]));
}

export function parametersOf(form: SharedForm): NearHole[] {
  return [...distinctUses(form).values()];
}

export function joinedForm(
  form: SharedForm,
  added: ReadonlyMap<string, Place>,
): SharedForm | undefined {
  const before = UNCHANGED.repeat(form.size);
  const places = new Map<string, Shared>();
  for (const [path, { hole, uses }] of form.places) {
    places.set(path, { hole, uses: `${uses}${added.get(path)?.index ?? UNCHANGED}` });
  }
  for (const [path, { hole, index }] of added) {
    places.set(path, places.get(path) ?? { hole, uses: `${before}${index}` });
  }
  const joined = { size: form.size + 1, places };
  return distinctUses(joined).size <= THRESHOLDS.maxParameters ? joined : undefined;
}
