export async function wait(users: User[]) { while (true) { const id = await next(); if (new Set(users).has(id)) { return; } } }
