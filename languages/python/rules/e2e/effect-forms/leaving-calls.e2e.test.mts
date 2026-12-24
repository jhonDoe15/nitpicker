import { useScripts, pythonLines as code } from '../../test-support/python-rule-scripts.mts';

const { itOutcomes, describeRules } = useScripts({
  enabled: process.env['NITPICKER_PYTHON_E2E'] === '1',
  hidden: ['swallowed-exception', 'retry-without-idempotency'],
});

const QUERY = 'row = repo.find(item)';

function indented(depth: number, lines: readonly string[]): string[] {
  return lines.map((line) => `${'    '.repeat(depth)}${line}`);
}

function inLoop(...lines: readonly string[]): string {
  return code('def f(repo, items):', '    for item in items:', ...indented(2, lines));
}

function leaving(...lines: readonly string[]): string {
  return inLoop('if item.open:', ...indented(1, lines));
}

function nested(...lines: readonly string[]): string {
  return code(
    'def f(repo, groups):',
    '    for group in groups:',
    '        for item in group:',
    '            if item.open:',
    ...indented(4, lines),
  );
}

const ONCE: readonly (readonly [string, string])[] = [
  ['a return after it', leaving(QUERY, 'return row')],
  ['a return of it', leaving('return repo.find(item)')],
  ['a raise after it', leaving(QUERY, 'raise ValueError(row)')],
  ['a break after it', leaving(QUERY, 'break')],
  [
    'a branch that returns either way',
    leaving(QUERY, 'if row:', '    return row', 'else:', '    return None'),
  ],
  [
    'a test of it with a return either way',
    leaving('if repo.find(item):', '    return item', 'return None'),
  ],
  [
    'a loop with its own continue',
    leaving(QUERY, 'for part in row:', '    if part:', '        continue', 'return row'),
  ],
  [
    'an except that raises',
    leaving(
      'try:',
      `    ${QUERY}`,
      '    return row',
      'except KeyError as error:',
      '    raise error',
    ),
  ],
  [
    'an except that goes on to a return',
    leaving('try:', `    ${QUERY}`, 'except KeyError:', '    row = None', 'return row'),
  ],
  ['a finally that returns', leaving('try:', `    ${QUERY}`, 'finally:', '    return item')],
  ['a with block', leaving('with item.lock:', `    ${QUERY}`, '    return row')],
  [
    'a case that returns',
    inLoop('match item.kind:', "    case 'a':", `        ${QUERY}`, '        return row'),
  ],
  [
    'a match on it that is followed by a return',
    leaving('match repo.find(item):', '    case 1:', '        pass', 'return item'),
  ],
  ['a return out of both loops', nested(QUERY, 'return row')],
  [
    'a break out of both loops',
    code(
      'def f(repo, groups):',
      '    for group in groups:',
      '        for item in group:',
      '            row = repo.find(item)',
      '            break',
      '        break',
    ),
  ],
];

const PER_ITEM: readonly (readonly [string, string, readonly string[]])[] = [
  ['nothing after it', leaving(QUERY), ['io-in-loop:4 repo.find()|database']],
  ['a continue after it', leaving(QUERY, 'continue'), ['io-in-loop:4 repo.find()|database']],
  [
    'a continue on the way',
    leaving(QUERY, 'if row:', '    continue', 'return row'),
    ['io-in-loop:4 repo.find()|database'],
  ],
  [
    'a continue behind a test of it',
    leaving('if repo.find(item):', '    continue', 'return item'),
    ['io-in-loop:4 repo.find()|database'],
  ],
  [
    'a return only sometimes',
    leaving(QUERY, 'if row:', '    return row'),
    ['io-in-loop:4 repo.find()|database'],
  ],
  [
    'a branch before it that returns',
    inLoop(QUERY, 'if row:', '    return row'),
    ['io-in-loop:3 repo.find()|database'],
  ],
  [
    'an except that goes on',
    leaving('try:', `    ${QUERY}`, '    return row', 'except KeyError:', '    row = None'),
    ['io-in-loop:5 repo.find()|database'],
  ],
  [
    'an except that continues',
    leaving('try:', `    ${QUERY}`, 'except KeyError:', '    continue', 'return row'),
    ['io-in-loop:5 repo.find()|database'],
  ],
  [
    'a finally that continues',
    leaving('try:', `    ${QUERY}`, '    return row', 'finally:', '    continue'),
    ['io-in-loop:5 repo.find()|database'],
  ],
  [
    'a suppressed exception',
    code('import contextlib', '', '') +
      leaving('with contextlib.suppress(KeyError):', `    ${QUERY}`, '    return row'),
    ['io-in-loop:8 repo.find()|database'],
  ],
  [
    'a loop else that continues',
    leaving(QUERY, 'for part in row:', '    pass', 'else:', '    continue', 'return row'),
    ['io-in-loop:4 repo.find()|database'],
  ],
  [
    'a case that goes on',
    inLoop(
      'match item.kind:',
      "    case 'a':",
      `        ${QUERY}`,
      '    case _:',
      '        return item',
    ),
    ['io-in-loop:5 repo.find()|database'],
  ],
  [
    'a break out of the inner loop only',
    nested(QUERY, 'break'),
    ['io-in-loop:5 repo.find()|database'],
  ],
  [
    'a function made per group',
    code(
      'def f(repo, groups):',
      '    for group in groups:',
      '        def first():',
      '            for item in group:',
      '                row = repo.find(item)',
      '                return row',
      '        first()',
    ),
    ['io-in-loop:5 repo.find()|database', 'io-in-loop:7 first() > repo.find()|database'],
  ],
  [
    'the test of a while loop',
    code('def f(repo, item):', '    while repo.find(item):', '        return item'),
    ['io-in-loop:2 repo.find()|database'],
  ],
];

describeRules('io-in-loop in a branch that leaves the loop', () => {
  itOutcomes(
    'leaves a query alone that runs at most once',
    ONCE.map(([name, source]) => [name, source, []]),
  );

  itOutcomes('reports a query that a next pass can follow', PER_ITEM);
});
