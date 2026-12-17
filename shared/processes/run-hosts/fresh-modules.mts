import { pathToFileURL } from 'node:url';
import type { Environment } from '../environment.mts';

/**
 * Set by a script that serves several packages in one process: the configuration modules it imports for a package
 * (the lint wrapper, the policy and the project's own configuration) are evaluated again for each value, so each
 * package reads its own environment, project root and files. Modules those import stay loaded.
 */
export const FRESH_MODULES_VARIABLE = 'NITPICKER_FRESH_MODULES';

/** The URL to import a configuration module from: a new one for each value of the fresh-modules variable. */
export function configModuleUrl(file: string, environment: Environment): string {
  const url = pathToFileURL(file);
  const fresh = environment[FRESH_MODULES_VARIABLE];
  if (fresh !== undefined && fresh !== '') {
    url.searchParams.set('run', fresh);
  }
  return url.href;
}
