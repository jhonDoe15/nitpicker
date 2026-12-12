import { container } from 'tsyringe';
declare function declared(token: string): unknown;
interface Source { find(token: string): unknown }
export const x = (s: Source) => [declared('a'), s.find('b')];
export const y: Map<string, string> = new Map();
export const z = y.get('a');
