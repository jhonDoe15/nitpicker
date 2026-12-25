export function twins(users: User[]) {
  for (let i = 0; i < users.length; i += 1) {
    for (let j = i + 1; j < users.length; j += 1) {
      if (users[i]!.email === users[j]!.email) merge(users[i]!, users[j]!);
    }
  }
}