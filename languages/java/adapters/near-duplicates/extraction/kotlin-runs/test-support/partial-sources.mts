const FIRST_VALUE = 'total';

type Side = {
  readonly head?: string;
  readonly before?: string;
  readonly extra?: string;
  readonly after?: string;
};

export function statements(list: string, value: string, extra = '', size = `${list}.size`): string {
  return `  log.info("start", ${list}.size)
  val ${value}: Int = client.fetch(${list}, "orders").size
  metrics.record("orders", ${value}, ${size})
  audit.write(${list}.first(), ${value} + ${size})
  cache.put("last", ${value})
${extra}  log.info("stop", ${list}.size)
  queue.push(${list}, ${value} * ${size})
  trace.mark(${value}, ${list}.last(), ${size})
`;
}

export const FIRST_TAIL = '  notify.send(total, "a", total * total)\n';
export const SECOND_TAIL = '  while (sum > 3) {\n    stop()\n  }\n';

export function side(shape: Side, list: string, value: string): string {
  const { head = `fun ${value === FIRST_VALUE ? 'one' : 'two'}(${list}: List<Int>)` } = shape;
  const { before = '', extra = '' } = shape;
  const { after = value === FIRST_VALUE ? FIRST_TAIL : SECOND_TAIL } = shape;
  return `${head} {\n${before}${statements(list, value, extra)}${after}}\n`;
}

export function sides(first: Side = {}, second: Side = {}): string {
  return `${side(first, 'xs', FIRST_VALUE)}\n${side(second, 'ys', 'sum')}`;
}

type Extracted = {
  readonly head?: (name: string, list: string) => string;
  readonly helper?: string;
  readonly inputs?: string;
  readonly arguments?: readonly [string, string];
  readonly before?: readonly [string, string];
  readonly after?: readonly [string, string];
  readonly body?: string;
};

export function extracted(shape: Extracted = {}): string {
  const { head = (name: string, list: string): string => `fun ${name}(${list}: List<Int>)` } =
    shape;
  const {
    helper = 'private fun',
    inputs = 'xs: List<Int>',
    body = statements('xs', FIRST_VALUE),
  } = shape;
  const { before = ['', ''], after = [FIRST_TAIL, SECOND_TAIL] } = shape;
  const [first, second] = shape.arguments ?? ['xs', 'ys'];
  return `${head('one', 'xs')} {
${before[0]}  val total: Int = sharedOneSteps(${first})
${after[0]}}

${helper} sharedOneSteps(${inputs}): Int {
${body}  return total
}

${head('two', 'ys')} {
${before[1]}  val sum: Int = sharedOneSteps(${second})
${after[1]}}
`;
}

export function preambles(first: string, second: string): [{ before: string }, { before: string }] {
  return [{ before: `  ${first}\n  if (a) b()\n` }, { before: `  ${second}\n  c(d, e)\n` }];
}
