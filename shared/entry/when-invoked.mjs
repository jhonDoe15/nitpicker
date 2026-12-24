import { realpathSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

/**
 * @template T
 * @param {string} moduleUrl
 * @param {(args: string[]) => T} main
 * @param {readonly string[]} [argv]
 * @returns {T | undefined}
 */
export function whenInvoked(moduleUrl, main, argv = process.argv) {
  const invoked = argv[1];
  if (!invoked || pathToFileURL(realpathSync(invoked)).href !== moduleUrl) {
    return undefined;
  }
  return main(argv.slice(2));
}
