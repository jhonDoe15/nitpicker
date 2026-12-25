import { stronglyConnected } from '../../../../../../shared/graph/strongly-connected.mts';

type Users = ReadonlyMap<string, ReadonlySet<string>>;

export function deadGroups(candidates: readonly string[], users: Users): string[][] {
  const known = new Set(candidates);
  function usersOf(key: string): string[] {
    return [...(users.get(key) ?? [])];
  }
  const links = candidates.flatMap((target) =>
    usersOf(target)
      .filter((user) => known.has(user))
      .map((source) => ({ source, target })),
  );
  const rings = stronglyConnected(candidates, links).filter((ring) => {
    const members = new Set(ring);
    return ring.every((key) => usersOf(key).every((user) => members.has(user)));
  });
  return [...candidates.filter((key) => !users.has(key)).map((key) => [key]), ...rings];
}
