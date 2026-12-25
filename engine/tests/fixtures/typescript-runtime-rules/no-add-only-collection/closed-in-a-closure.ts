export function createSessions() {
  const known: Set<'daily' | 'weekly'> = new Set();
  return {
    open: (key: 'daily' | 'weekly'): void => {
      known.add(key);
    },
    close: (): void => {},
  };
}
