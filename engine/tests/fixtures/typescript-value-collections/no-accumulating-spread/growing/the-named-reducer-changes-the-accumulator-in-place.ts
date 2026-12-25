function add(all: Users, user: User) { all[user.id] = user; return all; }
export const byId = (users: User[]) => users.reduce(add, {});
