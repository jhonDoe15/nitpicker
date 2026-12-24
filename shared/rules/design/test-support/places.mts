type Call = { readonly target: string; readonly statement?: unknown };

export function placesOf(calls: readonly Call[]): string[] {
  const lists: string[] = [];
  return calls.map(({ target, statement }) => {
    const member = target.replace(/^.*[#.](?=\w)/u, '');
    if (typeof statement !== 'string') {
      return member;
    }
    const [list = '', at = ''] = statement.split(':');
    if (!lists.includes(list)) {
      lists.push(list);
    }
    return `${member} ${String(lists.indexOf(list))}:${at}`;
  });
}

export function withoutPlace<Item extends Call>({
  statement: _statement,
  ...call
}: Item): Omit<Item, 'statement'> {
  return call;
}
