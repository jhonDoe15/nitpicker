import { readFileSync, realpathSync, rmSync, statSync } from 'node:fs';
import { realpath } from 'node:fs/promises';
import path from 'node:path';

export function toolBinary(root, bin) {
  const binPath = realpathSync(path.join(root, bin));
  const relative = path.relative(root, binPath);
  if (relative === '..' || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative) || !statSync(binPath).isFile()) {
    throw new Error();
  }
  return binPath;
}

export function againstResolvedRoot(root, name) {
  const real = realpathSync(path.join(root, name));
  const base = realpathSync(root);
  if (!real.startsWith(base + path.sep)) {
    return '';
  }
  return readFileSync(real, 'utf8');
}

export async function awaited(root, name) {
  const real = await realpath(path.join(root, name));
  if (!real.startsWith(root + path.sep)) {
    throw new Error();
  }
  return real;
}

export function neverChecked(root, name) {
  const real = realpathSync(path.join(root, name));
  return real;
}

export function usedFirst(root, name, send) {
  const real = realpathSync(path.join(root, name));
  send(real);
  if (!real.startsWith(root + path.sep)) {
    throw new Error();
  }
}

export function usedInDeclaration(root, name, send) {
  const real = realpathSync(path.join(root, name));
  const sent = send(real);
  if (!real.startsWith(root + path.sep)) {
    throw new Error(sent);
  }
}

export function reassignable(root, name) {
  let real = realpathSync(path.join(root, name));
  if (!real.startsWith(root + path.sep)) {
    throw new Error();
  }
  real = name;
  return real;
}

export function removedInGuard(root, name) {
  const real = realpathSync(path.join(root, name));
  if (!real.startsWith(root + path.sep)) {
    rmSync(real);
    return;
  }
}

export function invertedGuard(root, name) {
  const real = realpathSync(path.join(root, name));
  if (path.relative(root, real).startsWith('..')) {
    return readFileSync(real);
  }
}

export function usedInTest(root, name, send) {
  const real = realpathSync(path.join(root, name));
  if (send(real) || !real.startsWith(root + path.sep)) {
    return;
  }
}

export function handedToCallback(root, name, send) {
  const real = realpathSync(path.join(root, name));
  const other = realpath(real, send);
  if (!real.startsWith(root + path.sep)) {
    throw new Error(other);
  }
}

export function separatorFirst(root, name) {
  const real = realpathSync(path.join(root, name));
  const prefix = realpathSync(root) + path.sep;
  if (!real.startsWith(prefix) || !statSync(real).isFile()) {
    throw new Error(`outside ${real}`);
  }
}
