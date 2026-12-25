function nameOf(users: User[], id: string) {
const byId = new Map(users.map((user) => [user.id, user]));
  return byId.get(id);
}
export const all = (rows: Row[]) => rows.map((row) => nameOf(row.users, "a"));
