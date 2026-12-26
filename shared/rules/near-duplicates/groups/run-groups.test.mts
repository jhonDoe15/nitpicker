import { describe, expect, it } from 'vitest';
import { javascriptUnits } from '../../../near-duplicates/test-support/javascript.mts';
import { firstOf } from '../../facts/test-support/fact-fixtures.mts';
import type { Finding } from '../../../values/findings.mts';
import type { FactUnit } from '../../facts/typed/fact-types.mts';
import { nearDuplicateFindings } from '../near-duplicates.mts';

const OWN = [
  'if (order.isEmpty()) { throw new EmptyOrder(order); }',
  'for (const line of order.lines) { stock.reserve(line.sku, line.count); }',
  'const price = order.total * taxes.rate - order.discount / order.lines.length;',
  'while (queue.hasNext()) { queue.next().cancel("late"); }',
  'printer.warm(); printer.load(order.express); printer.label(order.id, order.address);',
  'return order.closed && order.paid ? undefined : [order.customer.mail, order.terms];',
];

function shipping(values: readonly string[]): string[] {
  const [table = 'parcels', weight = '20', carrier = 'post', zone = 'north', box = 'small'] =
    values;
  return [
    `const parcel = carriers.open("${table}", order.address, ${weight});`,
    `parcel.weigh(scale.read(order.lines), "${carrier}");`,
    `parcel.route(map.find(order.address, "${zone}"));`,
    `parcel.seal(boxes.take("${box}"), clock.now());`,
    'audit.record(parcel.id, order.id);',
  ];
}

const BILLING = [
  'const bill = ledger.open(order.customer.account);',
  'bill.add(order.total, taxes.of(order.customer.region));',
  'bill.due(calendar.after(clock.now(), order.terms));',
  'bill.sign(keys.current(), order.customer.name);',
  'ledger.close(bill, order.id);',
];

function unitOf(name: string, statements: readonly string[], file = 'src/orders.js'): FactUnit {
  const text = [`function ${name}(order) {`, ...statements, '}'].join('\n');
  const { tree } = firstOf(javascriptUnits(text, { file }));
  const end = statements.length + 2;
  return { file, name, start: 1, end, tokens: 10, final: false, tree };
}

function sharing(count: number, valuesOf: (index: number) => string[] = () => []): FactUnit[] {
  return OWN.slice(0, count).map((own, index) =>
    unitOf(`f${String(index)}`, [own, ...shipping(valuesOf(index))]),
  );
}

function findingsOf(units: readonly FactUnit[]): Finding[] {
  return nearDuplicateFindings(units, { analyzerName: 'reuse', isExcepted: () => false });
}

function groupsOf(units: readonly FactUnit[]): string[][] {
  return findingsOf(units).map(({ identity }) =>
    Array.from(identity.matchAll(/#(\w+)/gu), ([, name]) => String(name)),
  );
}

function sentencesOf(units: readonly FactUnit[]): string[] {
  return findingsOf(units).map(({ message }) => String(message.split(' If this is intended')[0]));
}

describe('functions that share a run of statements', () => {
  it('are one finding that names each of them with its lines', () => {
    expect(sentencesOf(sharing(5))).toEqual([
      'f4 is a copy of f0 (src/orders.js:3-7), f1 (src/orders.js:3-7), f2 (src/orders.js:3-7) ' +
        'and f3 (src/orders.js:3-7) in lines 3-7 here. ' +
        'Extract lines 3-7 into one function, and call it from all 5 places.',
    ]);
  });

  it('keep the text of a pair', () => {
    expect(sentencesOf(sharing(2))).toEqual([
      'f1 is a copy of f0 (src/orders.js:1) in lines 3-7 here and 3-7 there. ' +
        'Extract lines 3-7 into one function, and call it from both places.',
    ]);
  });

  it('are in both findings when they share two runs with different functions', () => {
    const [ship = '', bill = '', both = '', gap = ''] = OWN;
    const units = [
      unitOf('ship', [ship, ...shipping([])]),
      unitOf('bill', [bill, ...BILLING]),
      unitOf('both', [both, ...shipping([]), gap, ...BILLING]),
    ];

    expect(groupsOf(units)).toEqual([
      ['bill', 'both'],
      ['both', 'ship'],
    ]);
  });

  it('are one group while one function with four parameters can replace the run', () => {
    const values = (index: number) => ['a', '1', 'b', 'c'].map((value) => value + String(index));

    expect(groupsOf(sharing(4, (index) => values(index).with(1, String(index))))).toEqual([
      ['f0', 'f1', 'f2', 'f3'],
    ]);
  });

  it('stay named when the run needs a fifth parameter for all of them', () => {
    const changed = (index: number) =>
      ['parcels', '20', 'post', 'north', 'small'].map((value, place) =>
        place === index ? String(90 + index) : value,
      );
    const groups = groupsOf(sharing(6, changed));

    expect(groups.length).toBeGreaterThan(1);
    expect([...new Set(groups.flat())].toSorted()).toEqual(['f0', 'f1', 'f2', 'f3', 'f4', 'f5']);
  });

  it('are the same groups when the units come in another order', () => {
    const units = sharing(5);

    expect(findingsOf(units.toReversed())).toEqual(findingsOf(units));
  });

  it('are one finding when the same functions share two runs', () => {
    const labels = [
      ['a0', 'b0', 'c1', 'd1'],
      ['a0', 'b1', 'c0', 'd0'],
      ['a1', 'b1', 'c1', 'd2'],
      ['a1', 'b2', 'c0', 'd1'],
    ];
    const units = labels.map(([table = '', carrier = '', bill = '', key = ''], index) =>
      unitOf(`f${String(index)}`, [
        String(OWN[index]),
        `const parcel = carriers.open("${table}", order.address, 20);`,
        `parcel.weigh(scale.read(order.lines), "${carrier}");`,
        'parcel.route(map.find(order.address, "north"));',
        'parcel.seal(boxes.take("small"), clock.now());',
        String(OWN[(index + 1) % 4]),
        `const letter = printers.open("${bill}", order.customer, 30);`,
        `letter.write(scribe.read(order.notes), "${key}");`,
        'letter.stamp(post.find(order.customer, "south"));',
        'letter.fold(papers.take("large"), clock.now());',
      ]),
    );

    expect(sentencesOf(units)).toEqual([
      'f3 is a copy of f0 (src/orders.js:3-6 and 8-11), f1 (src/orders.js:3-6 and 8-11) and f2 ' +
        '(src/orders.js:3-6 and 8-11) in lines 3-6 and 8-11 here. Extract lines 3-6 and 8-11 ' +
        'into one function each, and call them from all 4 places.',
    ]);
  });
});
