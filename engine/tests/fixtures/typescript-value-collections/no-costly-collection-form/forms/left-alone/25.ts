const ROLES = ['owner', 'editor'];
export function leads(users: User[]) {
  return ROLES.map((role) => users.find((user) => user.role === role));
}