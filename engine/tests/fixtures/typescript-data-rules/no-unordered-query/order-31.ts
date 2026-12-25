export async function f1(store, n) { return store.findMany({ model: "session", limit: n }); }
export async function f2(store, n) { const options = { kind: "person", offset: n, limit: n }; return store.findMany(options); }
export async function f3(store, n) { return store.findMany({ where: { on: true }, take: n, sort: "id" }); }
export async function f4(store, n) { return store.findMany({ where: { on: true }, distinct: ["a"], take: n }); }
