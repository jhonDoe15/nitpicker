import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { readFile, readdir } from 'node:fs/promises';
import path from 'node:path';

function sources(root) {
  if (!existsSync(root)) {
    return [];
  }
  return readdirSync(root).filter((name) => name.endsWith('.java'));
}

const entries = (kind, root) => readdirSync(root, { withFileTypes: true });

async function later(root) {
  return readdir(root);
}

function through(root) {
  return sources(root);
}

function given(root, names) {
  if (names) {
    return names;
  }
  return readdirSync(root);
}

function moved(root) {
  root = '/';
  return readdirSync(root);
}

function endless(root) {
  return endless(root);
}

function* generated(root) {
  return readdirSync(root);
}

export async function listed(dir) {
  for (const name of await later(dir)) {
    await readFile(path.join(dir, name));
  }
  through(dir).map((name) => readFileSync(path.join(dir, name)));
  entries('java', dir).map((entry) => readFileSync(path.join(dir, entry.name)));
  return sources(dir).map((name) => readFileSync(path.join(dir, name)));
}

export function elsewhere(dir, other) {
  return sources(dir).map((name) => readFileSync(path.join(other, name)));
}

export function spread(dir) {
  return sources(...dir).map((name) => readFileSync(path.join(dir, name)));
}

export function unproven(dir) {
  given(dir).map((name) => readFileSync(path.join(dir, name)));
  moved(dir).map((name) => readFileSync(path.join(dir, name)));
  endless(dir).map((name) => readFileSync(path.join(dir, name)));
  generated(dir).map((name) => readFileSync(path.join(dir, name)));
}
