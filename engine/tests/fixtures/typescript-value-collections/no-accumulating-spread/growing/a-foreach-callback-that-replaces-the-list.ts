export function emails(users: User[]) {
  let result: string[] = [];
  users.forEach((user) => {
    if (user.active) result = [...result, user.email];
  });
  return result;
}
