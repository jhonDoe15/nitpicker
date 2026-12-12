import path from 'node:path';

/** The folder a parallel run shares TypeScript import scans through, so each workspace file is scanned once. */
export const IMPORT_SCANS_VARIABLE = 'NITPICKER_IMPORT_SCANS';

const FOLDER = 'import-scans';

export function importScansEnvironment(runFolder: string): Readonly<Record<string, string>> {
  return { [IMPORT_SCANS_VARIABLE]: path.join(runFolder, FOLDER) };
}
