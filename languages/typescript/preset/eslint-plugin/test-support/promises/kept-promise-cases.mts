export const PRELUDE = `type User = { id: string };
declare function fetchUser(id: string): Promise<User>;
declare function readName(id: string): string;
declare function report(error: unknown): void;
`;
const MODULE_MAP = `${PRELUDE}const users = new Map<string, Promise<User>>();\n`;

export const STORE = 'const user = fetchUser(id); users.set(id, user); return user;';
export const HIT = 'const cached = users.get(id); if (cached !== undefined) { return cached; }';

export function inModule(body: string, before = ''): string {
  return `${MODULE_MAP}${before}\nexport function load(id: string): Promise<User | undefined> { ${body} }`;
}

export function inAsync(body: string, before = ''): string {
  return `${MODULE_MAP}${before}\nexport async function load(id: string): Promise<User | undefined> { ${body} }`;
}

export function inFactory(body: string, parameters = ''): string {
  return `${PRELUDE}export function createLoader(${parameters}) { const users = new Map<string, Promise<User>>(); ${body} }`;
}

export function inClass(field: string, name: string, extra = ''): string {
  const load = `load(id: string) { const cached = this.${name}.get(id); if (cached) { return cached; } const user = fetchUser(id); this.${name}.set(id, user); return user; }`;
  return `${PRELUDE}export class Users { ${field} = new Map<string, Promise<User>>(); ${load} ${extra} }`;
}
