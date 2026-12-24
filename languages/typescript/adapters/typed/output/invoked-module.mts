import { realpathSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

export function isInvokedModule(moduleUrl: string): boolean {
  const invokedPath = process.argv[1];
  return invokedPath !== undefined && moduleUrl === pathToFileURL(realpathSync(invokedPath)).href;
}
