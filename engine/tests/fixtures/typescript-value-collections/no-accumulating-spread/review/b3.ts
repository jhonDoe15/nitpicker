export function run(users: User[]) { let box = first; for (const u of users) { box.items = [...box.items, u]; box = box.next; } }
