import { writeSync } from 'node:fs';

export function writeJsonList(descriptor: number, entries: readonly unknown[]): void {
  writeSync(descriptor, '[');
  for (const [position, entry] of entries.entries()) {
    writeSync(descriptor, `${position === 0 ? '' : ','}${JSON.stringify(entry)}`);
  }
  writeSync(descriptor, ']');
}
