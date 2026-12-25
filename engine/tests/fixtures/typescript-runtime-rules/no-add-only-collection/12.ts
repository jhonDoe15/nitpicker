class Deduplicator {
  private readonly seen = new Set<string>();

  mark(id: string): void {
    this.seen.add(id);
  }
}

export function count(ids: string[]): void {
  const once = new Deduplicator();
  ids.forEach((id) => once.mark(id));
}
