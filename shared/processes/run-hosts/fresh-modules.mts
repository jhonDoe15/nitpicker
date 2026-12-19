import { pathToFileURL } from 'node:url';
import type { Environment } from '../environment.mts';

/**
 * Set by a script that serves several packages in one process: the configuration modules it imports for a package
 * (the lint wrapper, the policy and the project's own configuration) are evaluated again for each value, so each
 * package reads its own environment, project root and files. Modules those import stay loaded.
 */
export const FRESH_MODULES_VARIABLE = 'NITPICKER_FRESH_MODULES';

/**
 * Set on the URL a caller imports the lint wrapper configuration from when it only reads the configuration (rule
 * ids, options, settings and rule `meta`) and never lints with it: the wrapper then loads no rule modules.
 */
export const METADATA_ONLY_PARAMETER = 'metadata-only';

function freshUrl(file: string, environment: Environment): URL {
  const url = pathToFileURL(file);
  const fresh = environment[FRESH_MODULES_VARIABLE];
  if (fresh !== undefined && fresh !== '') {
    url.searchParams.set('run', fresh);
  }
  return url;
}

/** The URL to import a configuration module from: a new one for each value of the fresh-modules variable. */
export function configModuleUrl(file: string, environment: Environment): string {
  return freshUrl(file, environment).href;
}

/** The URL of `configModuleUrl`, marked for a caller that only reads the configuration. */
export function metadataConfigModuleUrl(file: string, environment: Environment): string {
  const url = freshUrl(file, environment);
  url.searchParams.set(METADATA_ONLY_PARAMETER, '');
  return url.href;
}
