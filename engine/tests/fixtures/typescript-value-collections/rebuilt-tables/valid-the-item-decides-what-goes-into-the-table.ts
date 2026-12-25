export const all = (users: User[], ids: string[]) => ids.map((id) => new Map(users.filter((user) => user.level > id).map((user) => [user.id, user])).get(id));
