const byName = (a: User, b: User) =>
  a.name.localeCompare(b.name, undefined, { sensitivity: 'base' });
export const sort = (users: User[]) => [...users].sort(byName);
