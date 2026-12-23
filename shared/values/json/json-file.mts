import { readFileSync } from 'node:fs';
import { messageOf } from '../readers.mts';

export function jsonFile(file: string, reviver?: Parameters<typeof JSON.parse>[1]): unknown {
  try {
    return JSON.parse(readFileSync(file, 'utf8'), reviver);
  } catch (error) {
    if (!(error instanceof SyntaxError)) {
      throw error;
    }
    throw new SyntaxError(`Cannot read ${file} as JSON: ${messageOf(error)}`, { cause: error });
  }
}
