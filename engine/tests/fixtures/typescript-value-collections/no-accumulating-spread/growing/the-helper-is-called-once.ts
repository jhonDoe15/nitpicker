function add(entries: Users, user: User) { return { ...entries, [user.id]: user }; }
export const withOwner = (entries: Users, owner: User) => add(entries, owner);
