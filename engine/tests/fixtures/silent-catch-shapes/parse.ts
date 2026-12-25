import { readFileSync } from 'node:fs';

declare const cache: { save(value: unknown): void };
declare function isConfig(value: unknown): value is { name: string };

export function json(raw: string): unknown {
  try {
    return JSON.parse(raw);
  } catch {
    return undefined;
  }
}

export function checkedJson(raw: string): { name: string } | null {
  try {
    const value: unknown = JSON.parse(raw);
    return isConfig(value) ? value : null;
  } catch {
    return null;
  }
}

export function hostOf(address: string): string {
  try {
    return new URL(address).hostname;
  } catch {
    return '';
  }
}

export function decoded(part: string): string {
  try {
    return decodeURIComponent(part);
  } catch (error) {
    console.debug('not encoded', error);
    return part;
  }
}

export function pattern(text: string): RegExp | undefined {
  let found: RegExp | undefined;
  try {
    found = new RegExp(text);
  } catch {
    return undefined;
  }
  return found;
}

export function fileAndJson(path: string): unknown {
  try {
    return JSON.parse(readFileSync(path, 'utf8'));
  } catch { // swallowed
    return undefined;
  }
}

export async function responseJson(address: string): Promise<unknown> {
  try {
    return JSON.parse(await (await fetch(address)).text());
  } catch { // swallowed
    return {};
  }
}

export function parseAndSave(raw: string): boolean | undefined {
  try {
    const value: unknown = JSON.parse(raw);
    cache.save(value);
    return true;
  } catch { // swallowed
    return undefined;
  }
}

export function writesJson(value: unknown): string {
  try {
    return JSON.stringify(value);
  } catch { // swallowed
    return '';
  }
}
