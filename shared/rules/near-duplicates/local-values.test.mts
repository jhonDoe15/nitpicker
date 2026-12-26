import { describe, expect, it } from 'vitest';
import { javascriptUnits } from '../../near-duplicates/test-support/javascript.mts';
import { localValueAdvice } from './local-values.mts';
import { nearDuplicateFindings } from './near-duplicates.mts';
import type { NearSide } from './near-types.mts';
import { required } from '../../values/required.mts';

const PASSED =
  'Extract one function that takes the differing values as parameters, and call it from both places.';

function asFunction(names: string): string {
  return `${PASSED} Pass the value that reads ${names} as a function, because only the extracted function has it.`;
}

function functionOf(signature: string, body: string): string {
  return `function ${signature} {\n${body}\n}\n`;
}

function messagesFor(source: string): string[] {
  const units = javascriptUnits(source, { file: 'src/copies.js' }).map(
    ({ file, name, start, end, tree }) => ({
      file,
      name,
      start,
      end,
      tokens: 10,
      final: false,
      tree,
    }),
  );
  const context = { analyzerName: 'reuse', isExcepted: () => false };
  return nearDuplicateFindings(units, context).map(({ message }) => message);
}

function adviceFor(source: string): string {
  const messages = messagesFor(source);
  expect(messages).toHaveLength(1);
  return messages.join('').replace(/^.*?\. (?=Extract )| If this is intended.*$/gu, '');
}

function step(index: string): string {
  return `  const known = assets.filter((asset) => asset.visible && !asset.trashed);
  const index = known.findIndex((asset) => asset.id === current.id);
  audit.record('step', known.length, current.owner);
  return known[${index}];`;
}

function zoom(value: string): string {
  return `  const shown = elements.filter((element) => !element.hidden && element.layer === state.layer);
  audit.record('zoom', shown.length, state.owner);
  return render(shown, { zoom: ${value}, theme: state.theme });`;
}

function converted(value: string): string {
  return `  const converted = [];
  for (const value of values) {
    sink.accept(value, values.length);
    converted.push(${value});
  }
  sink.close(converted.length, 'converted');
  return converted;`;
}

function totals(kind: string, value: string): string {
  return `  const chosen = orders.filter((order) => !order.archived && order.state === sink.state);
  const total = chosen.reduce((sum, order) => sum + order.total, 0);
  sink.record(${kind}, chosen.length, orders.length);
  return sink.close(${value});`;
}

function shownRows(pick: string): string {
  return `  const shown = rows.filter((row) => row.visible && !row.archived);
  sink.record('rows', shown.length, rows.length);
  const label = sink.labels.get('rows', rows.length);
  return sink.close(shown.map(${pick}), label);`;
}

describe('the advice for values that a caller cannot pass', () => {
  it('asks for a function where the value reads a constant that only the copy has', () => {
    const advice = adviceFor(
      functionOf('nextAsset(assets, current)', step('index + 1')) +
        functionOf('previousAsset(assets, current)', step('index - 1')),
    );

    expect(advice).toBe(asFunction('index'));
  });

  it('asks for a function where the value reads the variable of a loop', () => {
    const advice = adviceFor(
      functionOf('toFahrenheit(values, sink)', converted('(value * 9) / 5 + 32')) +
        functionOf('toCelsius(values, sink)', converted('((value - 32) * 5) / 9')),
    );

    expect(advice).toBe(asFunction('value'));
  });

  it('asks for a function where the value reads the parameter of a function around it', () => {
    const advice = adviceFor(
      functionOf('byName(rows, sink)', shownRows('(row) => row.name')) +
        functionOf('byOwner(rows, sink)', shownRows('(row) => row.owner.id')),
    );

    expect(advice).toBe(asFunction('row'));
  });

  it('names each such variable once, in the order of the copy it reports', () => {
    const advice = adviceFor(
      functionOf('openTotals(orders, sink)', totals("'open'", 'total / chosen.length + total')) +
        functionOf('paidTotals(orders, sink)', totals("'paid'", 'total / chosen.length')),
    );

    expect(advice).toBe(asFunction('total and chosen'));
  });

  it('asks for a function where only the other copy reads a variable of its own', () => {
    const advice = adviceFor(
      functionOf('openTotals(orders, sink)', totals("'open'", 'orders.length')) +
        functionOf('paidTotals(orders, sink)', totals("'paid'", 'total')),
    );

    expect(advice).toBe(asFunction('total'));
  });

  it('asks for no function where the copies differ in no value', () => {
    const messages = messagesFor(
      functionOf('zoomIn(elements, state)', zoom('state.zoom')) +
        functionOf('zoomOut(elements, state)', zoom('state.zoom')),
    );

    expect(messages).toHaveLength(1);
    expect(messages.join('')).not.toContain('as a function');
  });

  it('keeps the short advice where the value reads only parameters, which the caller has', () => {
    const advice = adviceFor(
      functionOf('zoomIn(elements, state)', zoom('state.zoom + STEP')) +
        functionOf('zoomOut(elements, state)', zoom('state.zoom - STEP')),
    );

    expect(advice).toBe(PASSED);
  });

  it('keeps the short advice where the value is a function that reads only its own parameter', () => {
    const advice = adviceFor(
      functionOf('byName(rows, sink)', shownRows('(row) => row.name')) +
        functionOf('byOwner(rows, sink)', shownRows('ownerOf')),
    );

    expect(advice).toBe(PASSED);
  });
});

function unitOf(source: string): NearSide {
  const [unit] = javascriptUnits(source, { file: 'src/copies.js' });
  return { ...required(unit, 'a unit'), tokens: 10, final: false, side: 0 };
}

function bodyOf({ tree }: NearSide): NearSide['tree'] {
  return required(tree.children.at(-1), 'a body');
}

function adviceAbout(body: string, copy: NearSide): string {
  const read = bodyOf(unitOf(`function read(rows) {\n  ${body}\n}\n`));
  return localValueAdvice([{ a: read, b: read, passable: true }], [copy]);
}

describe('the names a differing value declares or a copy passes in', () => {
  const caller = unitOf('function open(rows) {\n  return rows;\n}\n');

  it('leaves out the error that the value catches itself', () => {
    const body = 'try { return rows[0]; } catch (error) { return error; }';

    expect(adviceAbout(body, caller)).toBe('');
  });

  it('counts no parameter of a copy that is not a function', () => {
    const block = { ...caller, tree: bodyOf(caller) };

    expect(adviceAbout('return rows;', block)).toBe(
      ' Pass the value that reads rows as a function, because only the extracted function has it.',
    );
    expect(adviceAbout('return rows;', caller)).toBe('');
  });
});
