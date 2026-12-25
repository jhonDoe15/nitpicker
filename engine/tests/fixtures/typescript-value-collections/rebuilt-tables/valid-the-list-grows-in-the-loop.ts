function nameOf(users: User[], id: string) {
const byId = new Map(users.map((user) => [user.id, user]));
  return byId.get(id);
}
export function all(ids: string[]) { const users: User[] = []; for (const id of ids) { nameOf(users, id); users.push({ id }); } }
