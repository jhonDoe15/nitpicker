const SPECIAL = /[.*+?^${}()|[\]\\]/g;

declare function escapeRegExp(value: string): string;

export function hasText(text: string, pattern: string) {
  return text.match(pattern);
}

export function findAll(text: string, pattern: RegExp) {
  return [...text.matchAll(pattern)];
}

export function build(term: string, other: string) {
  const safe = new RegExp(`^${escapeRegExp(term)}$`);
  const plain = new RegExp(other.replace(SPECIAL, '\\$&'));
  return [new RegExp(`^${term}$`), safe, plain, new RegExp('^' + other + '$')];
}

export function fromSource(source: RegExp, term: string) {
  return new RegExp(`${source.source}|${term}`);
}

export function fill(text: string, name: string, make: () => string) {
  const a = text.replace('{name}', name);
  const b = text.replaceAll('{name}', make);
  const c = text.replace('{name}', name.replace(/\$/g, '$$$$'));
  const d = !name.includes('$') ? text.replace('{name}', name) : text;
  return [a, b, c, d, text.replace('{count}', String(name.length))];
}

export function listed(text: string, name: string) {
  const typed = `\\b${name}`;
  const found = [typed, 'x'].some((pattern) => new RegExp(pattern, 'u').test(text));
  for (const pattern of [String.raw`^${name}`]) {
    if (new RegExp(pattern).test(text)) {
      return true;
    }
  }
  return found || ['a+'].map((pattern) => new RegExp(pattern).test(text)).includes(true);
}

export function rewritten(name: string) {
  return [`^${name}`].map((pattern) => {
    pattern = '^a';
    return new RegExp(pattern);
  });
}
