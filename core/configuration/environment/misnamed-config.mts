import { existsSync } from 'node:fs';
import path from 'node:path';
import { CONFIG_FILE_NAME } from '../../../shared/config.mts';

const NEAR_MISSES = [
  'nitpicker.config.jsonc',
  '.nitpickerrc',
  '.nitpickerrc.json',
  'nitpicker.json',
];

export function misnamedConfigNotes(projectRoot: string): string[] {
  if (existsSync(path.join(projectRoot, CONFIG_FILE_NAME))) {
    return [];
  }
  return NEAR_MISSES.filter((name) => existsSync(path.join(projectRoot, name))).map(
    (name) => `${name} is not read. Rename it to ${CONFIG_FILE_NAME} to use it.`,
  );
}
