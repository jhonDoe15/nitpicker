import fs from 'node:fs';
import { realpath } from 'node:fs/promises';
import path from 'node:path';

export function tried(root: string, name: string) {
  let real;
  try {
    real = fs.realpathSync(path.join(root, name));
  } catch {
    return undefined;
  }
  if (!real.startsWith(root + path.sep)) {
    return undefined;
  }
  return fs.readFileSync(real);
}

export async function awaited(root: string, name: string) {
  let real;
  try {
    real = await realpath(path.join(root, name));
  } catch (error) {
    throw new Error('missing', { cause: error });
  }
  if (!real.startsWith(root + path.sep)) {
    return undefined;
  }
  return fs.readFileSync(real);
}

export function positive(root: string, name: string) {
  const real = fs.realpathSync(path.join(root, name));
  const shown = path.basename(real);
  if (real.startsWith(root + path.sep) && fs.existsSync(real)) {
    return [shown, fs.readFileSync(real)];
  }
  return undefined;
}

export function swallowed(root: string, name: string) {
  let real;
  try {
    real = fs.realpathSync(path.join(root, name));
  } catch {
    console.log(name);
  }
  if (!real?.startsWith(root + path.sep)) {
    return undefined;
  }
  return fs.readFileSync(real);
}

export function finished(root: string, name: string) {
  let real;
  try {
    real = fs.realpathSync(path.join(root, name));
  } catch {
    return undefined;
  } finally {
    console.log(name);
  }
  if (!real.startsWith(root + path.sep)) {
    return undefined;
  }
  return fs.readFileSync(real);
}

export function usedFirst(root: string, name: string) {
  let real;
  try {
    real = fs.realpathSync(path.join(root, name));
    fs.readFileSync(real);
  } catch {
    return undefined;
  }
  if (!real.startsWith(root + path.sep)) {
    return undefined;
  }
  return fs.readFileSync(real);
}

export function setAgain(root: string, name: string, other: string) {
  let real;
  try {
    real = fs.realpathSync(path.join(root, name));
  } catch {
    return undefined;
  }
  if (!real.startsWith(root + path.sep)) {
    return undefined;
  }
  real = other;
  return fs.readFileSync(real);
}

export function outside(root: string, name: string) {
  const real = fs.realpathSync(path.join(root, name));
  if (real.startsWith(root + path.sep)) {
    console.log(name);
  }
  return fs.readFileSync(real);
}

export function otherwise(root: string, name: string) {
  const real = fs.realpathSync(path.join(root, name));
  if (real.startsWith(root + path.sep)) {
    return undefined;
  } else {
    return fs.readFileSync(real);
  }
}

export function early(root: string, name: string) {
  const real = fs.realpathSync(path.join(root, name));
  if (fs.existsSync(real) && real.startsWith(root + path.sep)) {
    return fs.readFileSync(real);
  }
  return undefined;
}

export function sibling(root: string, name: string) {
  const real = fs.realpathSync(path.join(root, name));
  const beside = path.join(real, 'beside');
  if (real.startsWith(root + path.sep)) {
    return undefined;
  }
  return beside;
}

export function hoisted(root: string, name: string) {
  function load() {
    return fs.readFileSync(real);
  }
  const real = fs.realpathSync(path.join(root, name));
  if (real.startsWith(root + path.sep)) {
    return load();
  }
  return load();
}
