import { statSync } from 'node:fs';
import path from 'node:path';
import { checkoutModulePath } from '../../../../../shared/paths/checkout-module.mts';

export function policyPath(
  policyRoot: string,
  relativePath: string,
  resolved = relativePath,
): string {
  const root = path.resolve(policyRoot);
  const filePath = checkoutModulePath(path.resolve(root, resolved));
  if (!filePath.startsWith(root + path.sep)) {
    throw new Error(`Policy path must stay within the policy root: ${relativePath}`);
  }
  if (!statSync(filePath).isFile()) {
    throw new Error(`Policy path is not a regular file: ${relativePath}`);
  }
  return filePath;
}
