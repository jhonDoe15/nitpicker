function createDeduplicator() {
  const seen = new Set<string>();
  return (id: string): void => {
    seen.add(id);
  };
}

export function count(ids: string[]): void {
  const mark = createDeduplicator();
  ids.forEach((id) => mark(id));
}
