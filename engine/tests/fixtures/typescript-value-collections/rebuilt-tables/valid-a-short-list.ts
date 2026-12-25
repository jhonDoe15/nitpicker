const USERS = [{ id: 'a' }, { id: 'b' }];
export const all = (ids: string[]) => ids.map((id) => new Map(USERS.map((user) => [user.id, user])).get(id));
