class Deduplicator {
  private readonly seen = new Set<string>();

  mark(id: string): void {
    this.seen.add(id);
  }
}

export const incoming = new Deduplicator();
