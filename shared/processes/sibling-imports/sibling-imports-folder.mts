import path from 'node:path';

export const SIBLING_IMPORTS_VARIABLE = 'NITPICKER_SIBLING_IMPORTS';

const FOLDER = 'sibling-imports';

export function siblingImportsEnvironment(runFolder: string): Readonly<Record<string, string>> {
  return { [SIBLING_IMPORTS_VARIABLE]: path.join(runFolder, FOLDER) };
}
