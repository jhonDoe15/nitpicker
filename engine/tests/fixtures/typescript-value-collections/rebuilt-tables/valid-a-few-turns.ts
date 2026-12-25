function nameOf(users: User[], id: string) {
const byId = new Map(users.map((user) => [user.id, user]));
  return byId.get(id);
}
export const all = (users: User[]) => ["a", "b"].map((id) => nameOf(users, id));
