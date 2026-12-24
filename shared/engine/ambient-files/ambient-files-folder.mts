import path from 'node:path';

/** The folder a parallel run shares each parent tsconfig's ambient files through, so they are looked for once. */
export const AMBIENT_FILES_VARIABLE = 'NITPICKER_AMBIENT_FILES';

const FOLDER = 'ambient-files';

export function ambientFilesEnvironment(runFolder: string): Readonly<Record<string, string>> {
  return { [AMBIENT_FILES_VARIABLE]: path.join(runFolder, FOLDER) };
}
