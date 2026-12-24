export function required<Item>(item: Item | undefined, description: string): Item {
  if (item === undefined) {
    throw new TypeError(`Missing ${description}`);
  }
  return item;
}
