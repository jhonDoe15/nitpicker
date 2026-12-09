import { nanoid } from 'nanoid';
export function genId(): string { return nanoid(); }
export const timeId = (): string => `t-${String(Date.now())}`;
export const stableId = (item: { id: string }): string => item.id;
export function loggedId(item: { id: string }): string { track(Math.random()); return item.id; }
function hidden(): number { return Math.random(); }
export { hidden };
