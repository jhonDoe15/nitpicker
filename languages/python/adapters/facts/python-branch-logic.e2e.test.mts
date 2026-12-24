import { afterEach, describe, expect, it } from 'vitest';
import { createFactsProjects } from './test-support/facts-projects.mts';

const pythonE2eEnabled = process.env['NITPICKER_PYTHON_E2E'] === '1';

const { factsOf, cleanup } = createFactsProjects();

afterEach(cleanup);

function decided(text: string): string[] {
  return factsOf({ 'src/shop/rules.py': text })
    .findings()
    .filter(({ rule }) => rule === 'decided-condition')
    .map(({ location, message }) => `${String(location?.line)}: ${message.split('. ')[0] ?? ''}`);
}

function branches(text: string): string[] {
  return factsOf({ 'src/shop/rules.py': text })
    .findings()
    .filter(({ rule }) => rule === 'duplicate-branch')
    .map(
      ({ location, classification, message }) =>
        `${String(location?.line)} ${classification}: ${message.split(' If ')[0] ?? ''}`,
    );
}

describe.skipIf(!pythonE2eEnabled)('decided-condition over Python functions', () => {
  it.each([
    ['forgets the test after an earlier call', 'show(reset(), box.n == 1 and flag)', []],
    ['forgets the test after an earlier operand', 'reset() and box.n == 1', []],
    [
      'keeps the test before a later call',
      'show(box.n == 1 and flag, reset())',
      [
        '2: `box.n == 1` is always true here: it is in the true branch of the conditional `box.n == 1` on line 2',
      ],
    ],
  ])('%s in the branch of a conditional', (_name, value, expected) => {
    const text = `def pick(box, flag):\n    return ${value} if box.n == 1 else None\n`;

    expect(decided(text)).toEqual(expected);
  });

  it('reports checks that guards, elif arms and `and` operands decide', () => {
    const text = [
      'def size(count, user, flag):',
      '    if count > 10:',
      '        return "many"',
      '    if count > 20:',
      '        return "lots"',
      '    if user is None:',
      '        raise ValueError("user")',
      '    if user is not None and flag:',
      '        return "flagged"',
      '    elif flag:',
      '        return "dead"',
      '    return "few"',
      '',
    ].join('\n');

    expect(decided(text)).toEqual([
      '4: `count > 20` is always false here: line 2 returns when `count > 10` is true, so the code it guards never runs',
      '10: `flag` is always false here: the conditions before it decide it together, so the code it guards never runs',
      '8: `user is not None` is always true here: line 6 throws when `user is None` is true',
    ]);
  });

  it('reports bool() of the value an if or a conditional already tested', () => {
    const text = [
      'def flag(x, fallback):',
      '    if x:',
      '        return bool(x)',
      '    return bool(x) if fallback else False',
      '',
      '',
      'def kept(x):',
      '    if x is not None:',
      '        return bool(x)',
      '    return bool(x)',
      '',
    ].join('\n');

    expect(decided(text)).toEqual([
      '4: `bool(x)` is always false here: line 2 returns when `x` is true',
      '3: `bool(x)` is always true here: it is inside the `if (x)` on line 2',
    ]);
  });

  it('leaves bool() alone after a call that can change the attribute', () => {
    const text = [
      'def changed(order, reset):',
      '    return order.paid and reset(order) and bool(order.paid)',
      'def unchanged(order, reset):',
      '    return reset(order) and order.paid and bool(order.paid)',
    ].join('\n');

    expect(decided(text)).toEqual([
      '4: `bool(order.paid)` is always true here: it is only reached when `order.paid` is true',
    ]);
  });

  it('reports bool() of an attribute or after an and that the test decides', () => {
    const text = [
      'def attr(o):',
      '    if o.x:',
      '        return bool(o.x)',
      '    return False',
      '',
      '',
      'def chain(x):',
      '    return x and bool(x)',
      '',
    ].join('\n');

    expect(decided(text)).toEqual([
      '3: `bool(o.x)` is always true here: it is inside the `if (o.x)` on line 2',
      '8: `bool(x)` is always true here: it is only reached when `x` is true',
    ]);
  });

  it('forgets a guard after the name is assigned or a call may change a module name', () => {
    const text = [
      'LIMIT = 3',
      '',
      '',
      'def clamp(n):',
      '    if n > 10:',
      '        return 10',
      '    n = n * 2',
      '    if n > 10:',
      '        return 11',
      '    if LIMIT > 3:',
      '        return 3',
      '    reload()',
      '    if LIMIT > 3:',
      '        return 4',
      '    return n',
      '',
    ].join('\n');

    expect(decided(text)).toEqual([]);
  });

  it('forgets names that match, except and with bind, and leaves `== True` undecided', () => {
    const text = [
      'def parse(n, cmd, x, path):',
      '    if n > 5:',
      '        return 1',
      '    match cmd:',
      '        case "a":',
      '            n = 10',
      '    if n > 5:',
      '        return 2',
      '    if x == 1:',
      '        if x == True:',
      '            return 3',
      '    if path is None:',
      '        return 4',
      '    with open("a") as path:',
      '        pass',
      '    if path is None:',
      '        return 5',
      '    try:',
      '        pass',
      '    except ValueError as path:',
      '        pass',
      '    if path is None:',
      '        return 6',
      '    if x > 10:',
      '        return 7',
      '    if 0 < x < 20:',
      '        return 8',
      '    return 0',
      '',
    ].join('\n');

    expect(decided(text)).toEqual([
      '26: `x < 20` is always true here: the conditions before it decide it together',
    ]);
  });
});

describe.skipIf(!pythonE2eEnabled)('duplicate-branch over Python functions', () => {
  it('reports equal arms that are not adjacent elif arms, which Ruff SIM114 reports', () => {
    const text = [
      'def label(code):',
      '    if code == 1:',
      '        return "low"',
      '    elif code == 2:',
      '        return "low"',
      '    elif code == 3:',
      '        return "mid"',
      '    elif code == 4:',
      '        return "low"',
      '    return "high"',
      '',
      '',
      'def scale(n, wide):',
      '    if wide:',
      '        doubled = n * 2',
      '        return doubled',
      '    else:',
      '        doubled = n * 2',
      '        return doubled',
      '',
    ].join('\n');

    expect(branches(text)).toEqual([
      '4 enforceable: The arms for `code == 1` (line 2), `code == 2` (line 4) and `code == 4` (line 8) have the same body. Keep the conditions in order and extract the shared behavior, or change the arm that should differ.',
      '18 enforceable: The arms for `wide` (line 14) and `else` (line 18) have the same body. Merge them into one arm, or change the arm that was meant to differ.',
    ]);
  });

  it('leaves out an arm behind a condition that may hold at the same time', () => {
    const text = [
      'def label(code, strict):',
      '    if code == 1:',
      '        return "low"',
      '    elif code == 3:',
      '        return "mid"',
      '    elif strict and code != 4:',
      '        return "low"',
      '    return "high"',
      '',
    ].join('\n');

    expect(branches(text)).toEqual([]);
  });

  it('keeps arms apart when a lambda parameter hides the variable the arm reads', () => {
    const text = [
      'def order(a, b, x, y, items):',
      '    if a:',
      '        print(x)',
      '        items.sort(key=lambda x: x.k)',
      '    elif b:',
      '        return 0',
      '    else:',
      '        print(y)',
      '        items.sort(key=lambda y: y.k)',
      '    return 1',
      '',
    ].join('\n');

    expect(branches(text)).toEqual([]);
  });

  it('reports, as report-only, adjacent guards with one body and an if whose inner else repeats the outer else', () => {
    const text = [
      'def find(order, flag, other, queue):',
      '    if order is None:',
      '        return 0',
      '    if len(order.items) == 0 or other:',
      '        return 0',
      '    if flag:',
      '        if not other:',
      '            return 1',
      '        else:',
      '            return 2',
      '    else:',
      '        return 2',
      '    if flag:',
      '        return 3',
      '    if queue.pop():',
      '        return 3',
      '    return 4',
      '',
    ].join('\n');

    expect(branches(text)).toEqual([
      '2 descriptive: The guards `order is None` (line 2) and `len(order.items) == 0 or other` (line 4) have the same body. Merge them into one guard: `if order is None or len(order.items) == 0 or other:`.',
      '6 descriptive: The `else` on line 12 repeats the inner `else` of the `if` on line 7. Use one test, `if flag and not other:`, for the inner branch, and keep a single `else`.',
    ]);
  });
});
