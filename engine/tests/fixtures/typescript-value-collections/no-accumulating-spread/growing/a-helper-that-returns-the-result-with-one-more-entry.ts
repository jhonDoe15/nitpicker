function add(entries: Users, user: User): Users {
  return { ...entries, [user.id]: user };
}
export function byId(users: User[]) {
  let entries: Users = {};
  for (const user of users) entries = add(entries, user);
  return entries;
}
