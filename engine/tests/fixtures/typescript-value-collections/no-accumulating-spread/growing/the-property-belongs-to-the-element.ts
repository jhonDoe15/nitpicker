export function tag(users: User[]) {
  for (const user of users) user.tags = [...user.tags, 'seen'];
}
