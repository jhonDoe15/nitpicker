function add(all: Users, user: User): Users {
  return { ...all, [user.id]: user };
}
export const byId = (users: User[]) => users.reduce(add, {});
