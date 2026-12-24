import { readFileSync } from 'node:fs';
import path from 'node:path';

const BASE = '/srv/';

function inside(file) {
  if (!file.startsWith(BASE)) {
    throw new Error();
  }
}

const insideRoot = (root, file) => {
  const rel = path.relative(root, file);
  if (rel === '..' || rel.startsWith(`..${path.sep}`)) {
    throw new Error();
  }
};

async function insideLater(file) {
  inside(file);
  if (!file.startsWith(BASE)) {
    throw new Error();
  }
}

function returnsOnly(file) {
  if (!file.startsWith(BASE)) {
    return;
  }
}

function skips(file) {
  if (quick) {
    return;
  }
  if (!file.startsWith(BASE)) {
    throw new Error();
  }
}

export function thrown(name) {
  const full = path.join('/srv', name);
  inside(full);
  return readFileSync(full);
}

export function thrownWithRoot(name) {
  const full = path.join('/srv', name);
  insideRoot('/srv', full);
  return readFileSync(full);
}

export async function awaited(name) {
  const full = path.join('/srv', name);
  await insideLater(full);
  return readFileSync(full);
}

export function notAwaited(name) {
  const full = path.join('/srv', name);
  insideLater(full);
  return readFileSync(full);
}

export function returned(name) {
  const full = path.join('/srv', name);
  returnsOnly(full);
  return readFileSync(full);
}

export function skipped(name) {
  const full = path.join('/srv', name);
  skips(full);
  return readFileSync(full);
}

export function relativeExact(name) {
  const full = path.join('/srv', name);
  const rel = path.relative('/srv', full);
  if (rel === '..' || rel.startsWith('..' + path.sep) || path.isAbsolute(rel)) {
    return '';
  }
  return readFileSync(full);
}

export function relativeNegated(name) {
  const full = path.join('/srv', name);
  const rel = path.relative('/srv', full);
  if (rel !== '..' && !rel.startsWith(`..${path.sep}`)) {
    return readFileSync(full);
  }
  return '';
}

export function relativeParentPasses(name) {
  const full = path.join('/srv', name);
  if (path.relative('/srv', full).startsWith(`..${path.sep}`)) {
    return '';
  }
  return readFileSync(full);
}

function lenient(file) {
  if (!file.startsWith(BASE)) {
    if (quick) {
      return;
    }
    throw new Error();
  }
}

export function lenientlyChecked(name) {
  const full = path.join('/srv', name);
  lenient(full);
  return readFileSync(full);
}

export function backslashAssumed(name) {
  const full = path.join('/srv', name);
  const rel = path.relative('/srv', full);
  if (rel === '..' || rel.startsWith('../')) {
    return '';
  }
  return readFileSync(full);
}

function typedReceiver(this: void, other, file) {
  if (!other.startsWith(BASE)) {
    throw new Error();
  }
}

export function otherArgumentChecked(name) {
  const full = path.join('/srv', name);
  typedReceiver('/srv/a', full);
  return readFileSync(full);
}
