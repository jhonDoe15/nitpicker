const RAW = String.raw`\$&`;
const NAMES: Record<string, string> = { a: 'x', b: '$1' };
const ALIASES: [RegExp, string][] = [[/^cp(\d+)$/, 'windows-$1']];

export function authored(text: string, key: string) {
  const escaped = text.replaceAll(/[.]/g, String.raw`\$&`).replaceAll(/[.]/g, RAW);
  const named = escaped.replaceAll(/(a)/g, NAMES[key]!);
  for (const [pattern, alias] of ALIASES) {
    text = text.replace(pattern, alias);
  }
  return ALIASES.reduce((name, [pattern, alias]) => name.replace(pattern, alias), named);
}

export function foreign(text: string, name: string, names: Record<string, string>) {
  const table = { a: name };
  return text.replace('a', table.a).replace('b', names['b']!);
}

export function changed(text: string, input: string, key: string) {
  const options = { sep: '-' };
  options.sep = input;
  const merged = { a: 'x' };
  Object.assign(merged, { a: input });
  const cache: Record<string, string> = {};
  cache[key] = input;
  const rows: [string, string][] = [];
  rows.push(['{x}', input]);
  for (const [from, to] of rows) {
    text = text.replace(from, to);
  }
  const folded = ALIASES.reduce(([name, last], [pattern]) => [name.replace(pattern, last), last], [
    text,
    input,
  ]);
  return text
    .replace('a', options.sep)
    .replace('b', merged.a)
    .replace('c', cache[key]!)
    .concat(folded[0]!);
}
