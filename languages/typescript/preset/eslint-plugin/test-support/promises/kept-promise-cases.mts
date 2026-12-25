export const PRELUDE = `type User = { id: string };
declare function fetchUser(id: string): Promise<User>;
declare function readName(id: string): string;
declare function report(error: unknown): void;
`;
const MODULE_MAP = `${PRELUDE}const users = new Map<string, Promise<User>>();\n`;

export const STORE = 'const user = fetchUser(id); users.set(id, user); return user;';
export const HIT = 'const cached = users.get(id); if (cached !== undefined) { return cached; }';

export const inModule = (body: string, before = '') =>
  `${MODULE_MAP}${before}\nexport function load(id: string): Promise<User | undefined> { ${body} }`;
export const inAsync = (body: string, before = '') =>
  `${MODULE_MAP}${before}\nexport async function load(id: string): Promise<User | undefined> { ${body} }`;
export const inFactory = (body: string, parameters = '') =>
  `${PRELUDE}export function createLoader(${parameters}) { const users = new Map<string, Promise<User>>(); ${body} }`;
export const inClass = (field: string, name: string, extra = '') =>
  `${PRELUDE}export class Users { ${field} = new Map<string, Promise<User>>(); load(id: string) { const cached = this.${name}.get(id); if (cached) { return cached; } const user = fetchUser(id); this.${name}.set(id, user); return user; } ${extra} }`;
