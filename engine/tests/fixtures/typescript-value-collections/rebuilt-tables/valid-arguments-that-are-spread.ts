function nameOf(users: User[], id: string) {
const byId = new Map(users.map((user) => [user.id, user]));
  return byId.get(id);
}
export const all = (given: Given[]) => given.map((each) => nameOf(...each));
