export function visible(users: User[], roles: string[]) {
  return users.filter((user) => roles.includes(user.role));
}