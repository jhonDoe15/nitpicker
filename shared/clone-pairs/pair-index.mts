import { addToGroup } from '../lists/lists.mts';

type Sided = {
  readonly first: { readonly file: string };
  readonly second: { readonly file: string };
};

function pairKey({ first, second }: Sided): string {
  return first.file <= second.file
    ? `${first.file}\0${second.file}`
    : `${second.file}\0${first.file}`;
}

export function pairIndex<Item extends Sided>(
  items: readonly Item[],
): (pair: Sided) => readonly Item[] {
  const byPair = new Map<string, Item[]>();
  for (const item of items) {
    addToGroup(byPair, pairKey(item), item);
  }
  return (pair) => byPair.get(pairKey(pair)) ?? [];
}

export function firstPerPair<Item extends Sided>(
  same: (item: Item, kept: Item) => boolean,
): (item: Item) => boolean {
  const byPair = new Map<string, Item[]>();
  return (item) => {
    const key = pairKey(item);
    if (byPair.get(key)?.some((other) => same(item, other)) === true) {
      return false;
    }
    addToGroup(byPair, key, item);
    return true;
  };
}
