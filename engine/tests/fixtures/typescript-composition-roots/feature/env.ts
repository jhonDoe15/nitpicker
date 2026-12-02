import { env } from 'node:process';
import { exit as stop, env as environment } from 'node:process';
import process from 'node:process';

export const direct = process.env.API_URL;
export const bracket = process['env'];
export const optional = process?.env;
export const deno = Deno.env.get('X');
export const meta = import.meta.env.MODE;
export const global = globalThis.process.env;
export const imported = env.API_URL;
export const alias = environment;
export function bye(): void {
  stop(1);
}
export const unrelated = { env: 1 }.env;
