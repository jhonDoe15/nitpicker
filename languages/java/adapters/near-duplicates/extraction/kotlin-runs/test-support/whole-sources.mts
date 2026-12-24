const KEYWORD = 'fun';

type Copy = {
  readonly head?: string;
  readonly params?: string;
  readonly returns?: string;
  readonly list?: string;
  readonly extra?: string;
  readonly before?: string;
};

function statements(list: string, extra: string): string {
  return `  log.info("start", ${list}.size)
  val total: Int = client.fetch(${list}, "orders").size
  metrics.record("orders", total, ${list}.size)
  audit.write(${list}.first(), total + ${list}.size)
  cache.put("last", total)
${extra}`;
}

export function copy(name: string, list: string, shape: Copy = {}): string {
  const { head = KEYWORD, params = `${list}: List<Int>`, returns = '' } = shape;
  const { extra = '', before = '' } = shape;
  return `${before}${head} ${name}(${params})${returns} {\n${statements(shape.list ?? list, extra)}}\n`;
}

export function copies(first: Copy = {}, second: Copy = first): string {
  return `${copy('one', 'xs', first)}\n${copy('two', 'ys', second)}`;
}

type Merged = {
  readonly head?: string;
  readonly returns?: string;
  readonly parameters?: string;
  readonly body?: string;
  readonly first?: string;
  readonly second?: string;
  readonly comments?: string;
  readonly returned?: boolean;
};

export function merged(shape: Merged = {}): string {
  const { head = KEYWORD, returns = '', parameters = '', body = '', comments = '' } = shape;
  const { first = '', second = '', returned = false } = shape;
  const call = returned ? 'return sharedOne' : 'sharedOne';
  const helperHead = head === KEYWORD ? 'private fun' : `private ${head.replace('private ', '')}`;
  const tail = returned ? `${body}  return total\n` : body;
  return `${head} one(xs: List<Int>)${returns} {
  ${call}(xs${first})
}

${helperHead} sharedOne(xs: List<Int>${parameters})${returns} {
${statements('xs', tail)}}

${head} two(ys: List<Int>)${returns} {
${comments}  ${call}(ys${second})
}
`;
}
