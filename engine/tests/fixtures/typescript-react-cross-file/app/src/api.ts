export async function loadUser(id: string) { return { name: id }; }
export const loadTeam = async (id: string) => ({ name: id });
export const loadRole = async function (id: string) { return { name: id }; };
export default async function loadAll() { return []; }
export function readUser(id: string) { return cached.get(id); }
export const loadCached = cache(async (id: string) => ({ name: id }));
async function hidden() { return 1; }
