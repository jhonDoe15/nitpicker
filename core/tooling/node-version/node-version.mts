import { textOf } from '../../../shared/values/readers.mts';
import { versionDifference } from '../../../shared/support/versions.mts';

const MINIMUM_RANGE = /^>=\s*(?<version>\d+(?:\.\d+){0,2})$/u;

export function minimumNodeVersion(range: string): string | undefined {
  return MINIMUM_RANGE.exec(range.trim())?.groups?.['version'];
}

export function bunMessage(bunVersion: string | undefined, range: string): string | undefined {
  if (bunVersion === undefined) {
    return undefined;
  }
  const minimum = minimumNodeVersion(range) ?? range;
  return `nitpicker does not run on Bun ${bunVersion}. Run it with Node.js ${minimum} or newer (for example npx nitpicker); installing your project's packages with Bun is supported.`;
}

export function unsupportedNodeMessage(nodeVersion: string, range: string): string | undefined {
  const minimum = minimumNodeVersion(range);
  if (minimum === undefined) {
    return undefined;
  }
  if (versionDifference(nodeVersion, minimum) >= 0) {
    return undefined;
  }
  const major = textOf(minimum.split('.')[0]);
  return `nitpicker needs Node.js ${minimum} or newer, and this is Node.js ${nodeVersion.replace(/^v/u, '')}. Install a newer Node.js (for example with nvm install ${major}).`;
}

export function unloadableNodeMessage(nodeVersion: string, range: string, error: Error): string {
  const minimum = minimumNodeVersion(range) ?? range;
  return `nitpicker could not load on Node.js ${nodeVersion.replace(/^v/u, '')}: ${error.message}. Use an LTS release of Node.js ${minimum} or newer.`;
}
