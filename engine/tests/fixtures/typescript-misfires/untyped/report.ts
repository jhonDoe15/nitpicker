export const usage = `usage: tool [--preset <${names}>] [--label <label>]... [--fixable]`;
export const field = `<label>${name}</label>`;

import { MAX_SHOWN } from './limits';

export function annotate(files: string[], findings: string[], stdout: Stream) {
  const shownFiles = files.slice(0, MAX_SHOWN);
  stdout.write(shownFiles.join('\n'));
  const lines = [...findings.slice(0, 50).map(String), 'more'];
  stdout.write(lines.join('\n'));
  const rows = findings.slice(1);
  stdout.write(rows.join('\n'));
}

export const artifact = coordinates.split(':')[1];
export const value = param.split('=')[1];
export const [group, name] = coordinates.split(':');

export function sized(entries: Entry[]) {
  const blobs = entries.filter(isRegular);
  const input = blobs.map(({ object }) => object).join('\n');
  const sizes = git(input).split('\n');
  return blobs.map(({ file }, index) => [file, sizes[index]]);
}

export function unrelated(entries: Entry[], sizes: string[]) {
  const blobs = entries.filter(isRegular);
  return blobs.map(({ file }, index) => [file, sizes[index]]);
}

export function same(nodes: Node[], atoms: Node[], wanted: Set<Node>) {
  const kept = nodes.filter((node) => wanted.has(node));
  return kept.length === atoms.length && kept.every((node, index) => node === atoms[index]);
}

export function unchecked(nodes: Node[], atoms: Node[], wanted: Set<Node>) {
  const kept = nodes.filter((node) => wanted.has(node));
  return kept.every((node, index) => node === atoms[index]);
}
