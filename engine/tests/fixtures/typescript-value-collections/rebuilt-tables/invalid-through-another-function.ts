function nameOf(users: User[], id: string) {
const byId = new Map(users.map((user) => [user.id, user]));
  return byId.get(id);
}
function titled(users: User[], id: string) { return `x ${nameOf(users, id)}`; }
export function all(users: User[], ids: string[]) { for (const id of ids) { titled(users, id); } }
