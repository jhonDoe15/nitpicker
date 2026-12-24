function createDeduplicator() {
  const seen = new Set<string>();
  return (id: string): void => {
    seen.add(id);
  };
}

export const isNew = createDeduplicator();
