import { cpSync, readFileSync, rmSync } from 'node:fs';
import { findPackageJSON } from 'node:module';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { whenInvoked } from '../../shared/entry/when-invoked.mjs';

const PACKAGE_ROOT = fileURLToPath(new URL('../..', import.meta.url));
const FOLDERS = 'core/tooling/compilers/compiler-folders.json';
const SHIPPED_ROOT = 'compilers';

export function shipCompilers(root = PACKAGE_ROOT) {
  const folders = JSON.parse(readFileSync(path.join(root, FOLDERS), 'utf8'));
  const from = pathToFileURL(path.join(root, 'package.json'));
  cleanCompilers(root);
  for (const [name, folder] of Object.entries(folders)) {
    const source = path.dirname(findPackageJSON(name, from));
    const target = path.resolve(root, folder);
    if (!target.startsWith(path.resolve(root, SHIPPED_ROOT) + path.sep)) {
      throw new Error(`${folder} is outside ${SHIPPED_ROOT}`);
    }
    cpSync(source, target, {
      recursive: true,
      dereference: true,
      filter: (file) => path.basename(file) !== 'node_modules',
    });
  }
}

export function cleanCompilers(root = PACKAGE_ROOT) {
  rmSync(path.join(root, SHIPPED_ROOT), { recursive: true, force: true });
}

export function compilersCommand(args, root = PACKAGE_ROOT) {
  (args.includes('--clean') ? cleanCompilers : shipCompilers)(root);
}

whenInvoked(import.meta.url, (args) => {
  compilersCommand(args);
});
