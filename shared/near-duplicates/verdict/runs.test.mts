import { describe, expect, it } from 'vitest';
import { present } from '../tree/nodes.mts';
import { proveSource, provedSource } from '../test-support/prove.mts';

const RUN = `
    const header = request.headers.get(name);
    const parts = header.split(SEPARATOR, LIMIT);
    const token = decode(parts[1], options.encoding);
    audit.record(token, header, request.id);`;

function functions(first: string, second: string): string {
  return `function first(request, options, name) {${first}\n}\nfunction second(request, options, name) {${second}\n}`;
}

describe('partly shared statement runs', () => {
  it('finds a shared run between functions that differ around it', () => {
    const finding = provedSource(
      functions(
        `\n    prepare(request);${RUN}\n    return token.subject;`,
        `\n    if (options.strict) { reject(request, 'strict'); }${RUN}\n    return token.issuer;`,
      ),
    );

    expect(finding.verdict).toBe('partial-run');
    expect(finding.run).toEqual([
      { start: 3, end: 6 },
      { start: 11, end: 14 },
    ]);
  });

  it('finds a run nested at different depths in the two functions', () => {
    const finding = provedSource(
      functions(
        `\n    if (options.enabled) {${RUN}\n      return token.subject;\n    }\n    return null;`,
        `\n    log(request, name);${RUN}\n    send(token, options.target, request.id, name);`,
      ),
    );

    expect(finding.verdict).toBe('partial-run');
  });

  it('declines a run when two of its values are used after it', () => {
    const finding = proveSource(
      functions(
        `\n    prepare(request);${RUN}\n    return [token.subject, parts.length];`,
        `\n    if (options.strict) { reject(request, 'strict'); }${RUN}\n    return [token.issuer, parts.length];`,
      ),
    );

    expect(finding?.verdict).not.toBe('partial-run');
  });

  it('declines a run that returns from inside it', () => {
    const exiting = RUN.replace(
      'audit.record',
      'if (token === null) { return null; }\n    audit.record',
    );
    const finding = proveSource(
      functions(
        `\n    prepare(request);${exiting}\n    return token.subject;`,
        `\n    if (options.strict) { reject(request, 'strict'); }${exiting}\n    return token.issuer;`,
      ),
    );

    expect(finding?.verdict).not.toBe('partial-run');
  });

  it('declines a run that breaks out of the loop around it', () => {
    const loop = (body: string): string =>
      `\n    for (const entry of request.entries) {${body}\n    }\n    return options;`;
    const verdictWith = (run: string): string | undefined =>
      proveSource(
        functions(
          loop(`\n    prepare(entry);${run}`),
          loop(`\n    if (options.strict) { reject(entry, name); }${run}`),
        ),
      )?.verdict;
    const inner = RUN.replace(
      'audit.record',
      'for (const part of parts) { if (part === null) { break; } }\n    audit.record',
    );
    const outer = RUN.replace('audit.record', 'if (token === null) { break; }\n    audit.record');

    expect(verdictWith(inner)).toBe('partial-run');
    expect(verdictWith(outer)).not.toBe('partial-run');
  });

  it('counts a value the run writes and the loop reads before it on the next pass', () => {
    const run = `
      total = total + weigh(entry, options.scale);
      const label = describe(entry, total);
      audit.record(label, entry.id, name);
      metrics.observe(label, total, options.unit);`;
    const sides: [[string, string], [string, string]] = [
      ['prepare(total);', 'send(label);'],
      ['if (options.strict) { reject(total, name); }', 'queue.push(label, name);'],
    ];
    const straight = ([before, after]: [string, string]): string =>
      `\n    let total = 0;\n    const entry = request.first;\n    ${before}${run}\n    ${after}`;
    const loop = ([before, after]: [string, string]): string =>
      `\n    let total = 0;\n    for (const entry of request.entries) {\n      ${before}${run}\n      ${after}\n    }`;

    expect(proveSource(functions(straight(sides[0]), straight(sides[1])))?.verdict).toBe(
      'partial-run',
    );
    expect(proveSource(functions(loop(sides[0]), loop(sides[1])))?.verdict).not.toBe('partial-run');
  });

  it.each([
    ['two values', 'b', undefined],
    ['one value', 'c', 'partial-run'],
  ])(
    'counts %s the run carries to its next pass, read before it writes them',
    (_, name, verdict) => {
      const run = `
      a = advance(a, b, options.width, options.height, name);
      ${name} = refine(a, b, options.format, options.locale, name);
      trace(a, ${name}, options.limit, options.offset, name);`;
      const finding = proveSource(
        functions(
          `\n    let a = start(request); let b = 0; let c = 0;\n    while (request.open) {${run}\n    }\n    close(request);`,
          `\n    let c = 2; let b = 1; let a = other(options, 3);\n    if (options.enabled) { while (request.open) {${run}\n    } }\n    return b;`,
        ),
      );

      expect(finding?.verdict).toBe(verdict);
    },
  );

  it('spans a run from its first line to its last when the canonical order moves a statement', () => {
    const loop = `
    const toRemove = new BitSet();
    for (let i = 0; i < array.length; i++) {
      const count = occurrences.get(array[i]);
      if (count != null) {
        if (count.decrementAndGet() === 0) {
          occurrences.delete(array[i]);
        }
        toRemove.set(i);
      }
    }`;
    const finding = provedSource(
      functions(
        `
    const occurrences = new Map();
    for (const v of request) { increment(occurrences, Boolean(v)); }${loop}
    return removeAt(request, toRemove);`,
        `
    const occurrences = new Map(request.length);
    for (const v of request) { increment(occurrences, v); }${loop}
    return toArray(removeAt(request, toRemove), name);`,
      ),
    );

    expect(finding.verdict).toBe('partial-run');
    expect(present(finding.run).every(({ start, end }) => start <= end)).toBe(true);
  });
});

describe('several shared runs', () => {
  const OTHER = `
    const entry = cache.read(name, options.region);
    const value = unpack(entry.body, options.format);
    metrics.count(value, name, entry.age);
    trace.add(value, entry.body, options.region, name);`;
  const source = (first: string, second: string) =>
    functions(
      `\n    prepare(request);${first}\n    reject(request);${second}\n    return 1;`,
      `\n    log(name);${first}\n    while (options.busy) { wait(); }${second}\n    return 2;`,
    );

  it.each([
    ['the longer run comes first', `${RUN}\n    audit.close(token, name);`, OTHER],
    ['the longer run comes last', OTHER, `${RUN}\n    audit.close(token, name);`],
  ])('reports the run that shares the most when %s', (_case, first, second) => {
    expect(provedSource(source(first, second)).verdict).toBe('partial-run');
  });
});

describe('statement runs that only match out of step', () => {
  const run = (...steps: number[]): string => {
    const calls = steps.map(
      (step) => `\n    audit.record(request.headers, request.id, options.user, ${String(step)});`,
    );
    return `${calls.join('')}\n    send(options.target, request.id, name, options.user);`;
  };
  const around = (first: number[], second: number[]): string =>
    functions(
      `\n    prepare(request);${run(...first)}\n    return options.subject;`,
      `\n    if (options.strict) { reject(request, 'strict'); }${run(...second)}\n    return options.issuer;`,
    );

  it('declines a run whose statements line up one place apart', () => {
    expect(proveSource(around([1, 2], [2, 3]))).toBeUndefined();
  });

  it('finds the run when the same statements line up in step', () => {
    expect(provedSource(around([1, 2], [1, 2])).verdict).toBe('partial-run');
  });
});
