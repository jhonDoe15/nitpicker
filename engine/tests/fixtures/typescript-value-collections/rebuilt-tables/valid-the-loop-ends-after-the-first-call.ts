function nameOf(users: User[], id: string) {
const byId = new Map(users.map((user) => [user.id, user]));
  return byId.get(id);
}
export function first(users: User[], ids: string[]) { for (const id of ids) { return nameOf(users, id); } }
