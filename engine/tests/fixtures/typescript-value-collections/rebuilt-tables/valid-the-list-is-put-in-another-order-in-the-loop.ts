function nameOf(users: User[], id: string) {
const byId = new Map(users.map((user) => [user.id, user]));
  return byId.get(id);
}
export function all(users: User[], ids: string[]) { for (const id of ids) { nameOf(users, id); users.sort(byName); } }
