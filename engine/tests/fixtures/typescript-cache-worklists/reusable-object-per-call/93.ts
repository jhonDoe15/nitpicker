export const sort = (users: User[]) =>
  users.toSorted((a, b) => a.name.localeCompare(b.name, 'en', { numeric: true }));
