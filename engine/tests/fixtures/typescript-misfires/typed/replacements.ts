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
