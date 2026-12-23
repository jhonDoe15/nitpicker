import { sep } from 'node:path';
export const posix = (p: string) => p.split(sep).join('/');
const hidden = (value: number) => value * 31 + 7;
export function later(v: number) { return v * 31 + 7; }
