export const all = (users: User[], ids: string[]) => ids.map((id) => Object.fromEntries(users)[id]());
