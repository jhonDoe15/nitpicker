const add = (all: string[], user: User) => [...all, user.id];
export const ids = (users: User[]) => users.reduce(add, []);
