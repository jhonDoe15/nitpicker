export function added(before: User[], after: User[]) {
  return after.filter((user) => !before.map((old) => old.id).includes(user.id));
}