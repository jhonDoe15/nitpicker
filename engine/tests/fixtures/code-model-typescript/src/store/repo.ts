const rows = new Map<string, number>();

export const repo = {
  find(id: string) {
    const found = rows.get(id);
    if (found === undefined) {
      throw new RangeError(id);
    }
    return found;
  },
  save(id: string, total: number) {
    if (total < 0) {
      throw new RangeError(id);
    }
    rows.set(id, total);
    return total;
  },
  remove(id: string) {
    const known = rows.has(id);
    rows.delete(id);
    return known;
  },
  count() {
    let count = 0;
    for (const total of rows.values()) {
      count += total > 0 ? 1 : 0;
    }
    return count;
  },
};
