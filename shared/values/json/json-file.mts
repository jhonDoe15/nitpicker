import { readFileSync } from 'node:fs';
import { messageOf } from '../readers.mts';

export function jsonFile(file: string, reviver?: Parameters<typeof JSON.parse>[1]): unknown {
  try {
    return JSON.parse(readFileSync(file, 'utf8'), reviver);
  } catch (error) {
    throw new Error(`Cannot read ${file} as JSON: ${messageOf(error)}`, { cause: error });
  }
}
