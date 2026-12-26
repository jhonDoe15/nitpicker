import { describe, expect, it } from 'vitest';
import { withoutAllowedForms } from './ruff-allowed-forms.mts';

const finding = (rule: string, message: string, tool = 'ruff') => ({ tool, rule, message });
const magic = (value: string) =>
  finding(
    'PLR2004',
    `Magic value used in comparison, consider replacing \`${value}\` with a constant variable`,
  );

describe('magic numbers', () => {
  it.each(['-1', '0', '1', '2', '10', '100', '1000', '1_000', '0.0', '10.0', '1e3'])(
    'allow %s',
    (value) => {
      expect(withoutAllowedForms([magic(value)])).toEqual([]);
    },
  );

  it.each(['3', '7.5', '-2', '1001', '"text"'])('keep %s', (value) => {
    expect(withoutAllowedForms([magic(value)])).toEqual([magic(value)]);
  });

  it('keep a message that names no value', () => {
    const odd = finding('PLR2004', 'Magic value');

    expect(withoutAllowedForms([odd])).toEqual([odd]);
  });
});

describe('shell commands', () => {
  const fixed =
    'Starting a process with a shell: seems safe, but may be changed in the future; consider rewriting without `shell`';
  const risky = 'Starting a process with a shell, possible injection detected, security issue.';

  it.each(['S602', 'S604', 'S605'])(
    'allow a fixed command for %s and keep an injectable one',
    (rule) => {
      expect(withoutAllowedForms([finding(rule, fixed), finding(rule, risky)])).toEqual([
        finding(rule, risky),
      ]);
    },
  );

  it('keep the fixed-command message of another rule', () => {
    const other = finding('S609', fixed);

    expect(withoutAllowedForms([other])).toEqual([other]);
  });
});

describe('test files', () => {
  const inFile = (rule: string, path: string) => ({ ...finding(rule, 'm'), path });

  it.each(['ARG001', 'ARG002', 'DTZ005', 'PLR2004', 'S105', 'S311', 'ASYNC251'])(
    'drop %s in a file the project runs as tests',
    (rule) => {
      expect(
        withoutAllowedForms([inFile(rule, 'qa/check_a.py')], { testFiles: ['qa/check_a.py'] }),
      ).toEqual([]);
    },
  );

  it('keep them in other files and keep other rules in test files', () => {
    const kept = [inFile('ARG001', 'src/a.py'), inFile('F401', 'qa/check_a.py')];

    expect(withoutAllowedForms(kept, { testFiles: ['qa/check_a.py'] })).toEqual(kept);
  });
});

describe('test support', () => {
  const inFile = (rule: string, path: string) => ({ ...finding(rule, 'm'), path });
  const supportFiles = ['qa/servers/fake_tls.py', 'conftest.py'];

  it.each(['S501', 'S113', 'S324'])(
    'drop %s in the support files the rules script listed',
    (rule) => {
      const found = supportFiles.map((path) => inFile(rule, path));

      expect(withoutAllowedForms(found, { supportFiles })).toEqual([]);
    },
  );

  it('keep other rules there and security rules in production support folders', () => {
    const kept = [inFile('ARG001', 'conftest.py'), inFile('S501', 'shop/testing/ab_variants.py')];

    expect(withoutAllowedForms(kept, { supportFiles })).toEqual(kept);
  });
});

describe('sites the rules script allowed', () => {
  const at = (rule: string, line: number) => ({
    ...finding(rule, 'm'),
    path: 'a.py',
    location: { line, column: 5 },
  });
  const allowed = [
    { rule: 'S303', path: 'a.py', line: 4 },
    { rule: 'S506', path: 'a.py', line: 9 },
  ];

  it.each([
    ['S303', 4],
    ['S506', 9],
  ])('drop %s on line %s', (rule, line) => {
    expect(withoutAllowedForms([at(rule, line)], { allowed })).toEqual([]);
  });

  it.each([
    ['S303', 6],
    ['S506', 4],
    ['S324', 4],
  ])('keep %s on line %s', (rule, line) => {
    expect(withoutAllowedForms([at(rule, line)], { allowed })).toEqual([at(rule, line)]);
  });

  it('keep a site in another file', () => {
    const other = { ...at('S303', 4), path: 'b.py' };

    expect(withoutAllowedForms([other], { allowed })).toEqual([other]);
  });

  it.each([
    ['DTZ005', 'clock-now'],
    ['DTZ011', 'real-clock-in-test'],
    ['ASYNC110', 'sleep-in-test'],
    ['PLW1508', 'process-env-access'],
    ['PLW0129', 'tautological-assert'],
  ])('drop %s on a line where %s still reports', (rule, owner) => {
    const owned = [{ rule, path: 'a.py', line: 7, owner }];
    const keepsOwner = (site: { owner?: string | undefined }) => site.owner === owner;

    expect(withoutAllowedForms([at(rule, 7), at(rule, 8)], { allowed: owned, keepsOwner })).toEqual(
      [at(rule, 8)],
    );
  });

  it.each([
    ['DTZ005', 'clock-now'],
    ['ASYNC110', 'sleep-in-test'],
  ])('keep %s when an exception lifts its owner %s', (rule, owner) => {
    const owned = [{ rule, path: 'a.py', line: 7, owner }];

    expect(withoutAllowedForms([at(rule, 7)], { allowed: owned, keepsOwner: () => false })).toEqual(
      [at(rule, 7)],
    );
  });

  it('leave the decision on a site without an owner to keepsOwner', () => {
    const keepsOwner = (site: { owner?: string | undefined }) => site.owner !== 'clock-now';

    expect(withoutAllowedForms([at('S303', 4)], { allowed, keepsOwner })).toEqual([]);
  });
});

describe('ruff rules that overlap on one line', () => {
  const at = (rule: string, line: number) => ({
    ...finding(rule, 'm'),
    path: 'a.py',
    location: { line, column: 1 },
  });

  it.each([
    ['LOG015', 'G010'],
    ['ASYNC230', 'PTH123'],
    ['ASYNC240', 'PTH110'],
    ['PLE0115', 'PLW0602'],
    ['PLE0115', 'PLW0603'],
  ])('keep %s and drop %s on its line', (owner, owned) => {
    expect(withoutAllowedForms([at(owner, 3), at(owned, 3)])).toEqual([at(owner, 3)]);
  });

  it('keep G010 on another line', () => {
    expect(withoutAllowedForms([at('LOG015', 3), at('G010', 4)])).toEqual([
      at('LOG015', 3),
      at('G010', 4),
    ]);
  });

  it('keep G010 when an exception lifts LOG015', () => {
    expect(
      withoutAllowedForms([at('LOG015', 3), at('G010', 3)], {
        keepsOwner: ({ owner }) => owner !== 'LOG015',
      }),
    ).toEqual([at('LOG015', 3), at('G010', 3)]);
  });
});

type LineFinding = { tool: string; rule: string; path: string; location: { line: number } };

function itFiltersByLine(
  toFinding: (line: number) => LineFinding,
  lines: { readonly lineOf: (path: string, line: number) => string | undefined },
  { allowed, kept, subject }: { allowed: number[]; kept: number[]; subject: string },
): void {
  it.each(allowed)(`allow ${subject} on line %s`, (line) => {
    expect(withoutAllowedForms([toFinding(line)], lines)).toEqual([]);
  });

  it.each(kept)(`keep ${subject} on line %s`, (line) => {
    expect(withoutAllowedForms([toFinding(line)], lines)).toEqual([toFinding(line)]);
  });
}

describe('comment labels', () => {
  const era = (line: number) => ({
    ...finding('ERA001', 'Found commented-out code'),
    path: 'a.py',
    location: { line },
  });
  const lines: Readonly<Record<number, string>> = {
    1: '# Raises: ValueError',
    2: '    # Shape: (batch, channels)',
    3: '# e.g. foo(bar)',
    4: '# Example: compute([1, 2]) == 3',
    5: '# total = compute(1)',
    6: '# x: int = 3',
  };
  const lineOf = (_path: string, line: number) => lines[line];

  itFiltersByLine(era, { lineOf }, { allowed: [1, 2, 3, 4], kept: [5, 6], subject: 'the label' });
});

describe('lines that cannot be read', () => {
  const era = { ...finding('ERA001', 'Found commented-out code'), location: { line: 3 } };

  it('asks for the line of a finding without a path as the empty path', () => {
    const lineOf = (path: string) => (path === '' ? '# Raises: ValueError' : undefined);

    expect(withoutAllowedForms([era], { lineOf })).toEqual([]);
  });

  it('keeps a finding whose line the reader cannot give', () => {
    const lineOf = () => undefined;

    expect(withoutAllowedForms([{ ...era, path: 'a.py' }], { lineOf })).toEqual([
      { ...era, path: 'a.py' },
    ]);
  });
});

describe('other findings', () => {
  it('stay untouched, including those of other tools', () => {
    const rest = [
      finding('F401', 'unused'),
      finding('PLR2004', 'replacing `0` with a constant', 'mypy'),
      finding('python-rules', 'x', 'python-rules'),
    ];

    expect(withoutAllowedForms(rest)).toEqual(rest);
  });
});

describe('calendar parses', () => {
  const parse = (line: number) => ({
    tool: 'ruff',
    rule: 'DTZ007',
    path: 'a.py',
    location: { line },
  });
  const lines = [
    '',
    'day = datetime.strptime(text, "%Y-%m-%d").date()',
    'clock = datetime.datetime.strptime(text, "%H:%M").time()',
    'moment = datetime.strptime(text, "%Y-%m-%d")',
    'moment = datetime.strptime(text, "%Y-%m-%d").replace(year=1)',
  ];
  const lineOf = (_path: string, line: number) => lines[line];

  itFiltersByLine(
    parse,
    { lineOf },
    {
      allowed: [1, 2],
      kept: [3, 4],
      subject: 'a datetime parse',
    },
  );
});

describe('weak hashes that only derive a key', () => {
  const source = [
    'import hashlib',
    'def cache_key(',
    '    text: str,',
    ') -> str:',
    '    """',
    'Stored under this key.',
    '    """',
    '    return hashlib.md5(text.encode()).hexdigest()',
    'class Store:',
    '    def shard_of(self, user):',
    '        return hashlib.sha1(user).hexdigest()[:2]',
    '    def shard_token(self, user):',
    '        return hashlib.sha1(user).hexdigest()',
    'def cache_key_of(x): return hashlib.md5(x).hexdigest()',
    'def stable_id_of(text):',
    '    pass',
    '    return hashlib.md5(text).digest()',
    'def name_of(text):',
    '    return uuid.UUID(',
    '        bytes=hashlib.md5(text).digest(), version=3)',
    'def sign(text):',
    '    return hashlib.md5(text).hexdigest()',
    'def login(v):',
    '    return check(uuid.UUID(int=1), hashlib.md5(v).hexdigest())  # UUID(',
    'def cache_key_for(v):',
    '    digest = hashlib.md5(v).hexdigest()',
    '# store',
    '    save_password(digest)',
    'def verify_password(v):',
    '    def cache_key(x):',
    '        return hashlib.md5(x).hexdigest()',
    'digest = hashlib.md5(shard).hexdigest()',
  ];
  const lineOf = (_path: string, line: number) => source[line - 1];
  const at = (line: number) => ({
    ...finding('S324', 'm'),
    path: 'a.py',
    location: { line, column: (source[line - 1] ?? '').indexOf('hashlib') + 1 },
  });

  it.each([8, 11, 14, 17, 20])('drop the finding on line %s', (line) => {
    expect(withoutAllowedForms([at(line)], { lineOf })).toEqual([]);
  });

  it.each([13, 22, 24, 26, 31, 32])('keep the finding on line %s', (line) => {
    expect(withoutAllowedForms([at(line)], { lineOf })).toEqual([at(line)]);
  });
});
