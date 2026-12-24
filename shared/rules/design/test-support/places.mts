type Call = { readonly target: string; readonly statement?: unknown };

export function placesOf(calls: readonly Call[]): string[] {
  const lists: string[] = [];
  return calls.map(({ target, statement }) => {
    const member = target.replace(/^.*[#.]\b/u, '');
    if (typeof statement !== 'string') {
      return member;
    }
    const separator = statement.indexOf(':');
    const list = statement.slice(0, separator);
    if (!lists.includes(list)) {
      lists.push(list);
    }
    return `${member} ${String(lists.indexOf(list))}${statement.slice(separator)}`;
  });
}

export function withoutPlace<Item extends Call>({
  statement: _statement,
  ...call
}: Item): Omit<Item, 'statement'> {
  return call;
}
