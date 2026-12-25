export function holdsForAll<Item>(
  first: Item,
  neededBy: (item: Item) => readonly Item[] | undefined,
): boolean {
  const pending = new Set([first]);
  for (const item of pending) {
    const needed = neededBy(item);
    if (needed === undefined) {
      return false;
    }
    for (const each of needed) {
      pending.add(each);
    }
  }
  return true;
}
