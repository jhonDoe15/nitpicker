function nameOf(users: User[], id: string) {
const byId = new Map(users.map((user) => [user.id, user]));
  return byId.get(id);
}
function add(list: User[]) { list.push({ id: "x" }); }
export function all(users: User[], ids: string[]) { for (const id of ids) { nameOf(users, id); add(users); } }
