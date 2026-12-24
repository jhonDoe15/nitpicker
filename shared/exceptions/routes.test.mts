import { describe, expect, it } from 'vitest';
import { withExceptionRoutes } from './routes.mts';

const finding = (
  rule: string,
  overrides: {
    tool?: string;
    path?: string;
    message?: string;
    symbol?: string;
    classification?: string;
  } = {},
) => ({
  tool: 'tool',
  rule,
  path: 'src/a.ts',
  identity: `${rule}:1`,
  message: 'The base message.',
  classification: 'enforceable',
  ...overrides,
});

const route = (entry: string) =>
  `If this is intended, add ${entry} to "exceptions" in nitpicker.config.json.`;

describe('withExceptionRoutes', () => {
  it.each([
    ['mutant-survived', 'mutation'],
    ['mutant-nocoverage', 'pit'],
    ['stability-direction', 'coupling'],
    ['no-production-runtime', 'test-runtime'],
    ['type-only-production-dependency', 'test-runtime'],
    ['public-alternative-bypass', 'entry-points'],
    ['files', 'dead-code'],
    ['public-contract-production-use', 'coding-standards'],
    ['runtime-boundary/no-fetch', 'coding-standards'],
    ['callback-protocol/no-promise-callback', 'coding-standards'],
    ['no-production-cycles', 'dependency-architecture'],
    ['domain-does-not-import-adapters', 'dependency-architecture'],
  ])('appends the entry that accepts %s for its path', (rule, tool) => {
    expect(withExceptionRoutes([finding(rule, { tool })])).toEqual([
      finding(rule, {
        tool,
        message: `The base message. ${route(`{"rule":"${rule}","paths":["src/a.ts"],"reason":"..."}`)}`,
      }),
    ]);
  });

  it('names the function of a mutant and the declaration of an unused export', () => {
    expect(
      withExceptionRoutes([
        finding('mutant-survived', { tool: 'pit', symbol: 'demo.Calc#save(IIII)I' }),
        finding('exports', { tool: 'dead-code', symbol: 'helper' }),
      ]).map(({ message }) => message),
    ).toEqual([
      `The base message. ${route('{"rule":"mutant-survived","paths":["src/a.ts"],"function":"Calc.save","reason":"..."}')}`,
      `The base message. ${route('{"rule":"exports","paths":["src/a.ts"],"name":"helper","reason":"..."}')}`,
    ]);
  });

  it('escapes the glob characters of a printed path', () => {
    expect(
      withExceptionRoutes([
        finding('stability-direction', { tool: 'coupling', path: 'src/[id]/{x}/a.ts' }),
      ])[0]?.message,
    ).toBe(
      `The base message. ${route('{"rule":"stability-direction","paths":["src/\\\\[id\\\\]/\\\\{x\\\\}/a.ts"],"reason":"..."}')}`,
    );
  });

  it('ends a message that has no full stop before the entry', () => {
    expect(
      withExceptionRoutes([
        finding('stability-direction', { tool: 'coupling', message: 'a depends on b' }),
      ])[0]?.message,
    ).toBe(
      `a depends on b. ${route('{"rule":"stability-direction","paths":["src/a.ts"],"reason":"..."}')}`,
    );
  });

  it('leaves descriptive findings, other rules and rules of another tool alone', () => {
    const findings = [
      finding('mutant-survived', { tool: 'mutation', classification: 'descriptive' }),
      finding('function-lines-limit', { tool: 'structure' }),
      finding('files', { tool: 'eslint' }),
    ];
    expect(withExceptionRoutes(findings)).toEqual(findings);
  });

  it('routes the rules it is given', () => {
    expect(withExceptionRoutes([finding('exports')], ['exports'])).toEqual([
      finding('exports', {
        message: `The base message. ${route('{"rule":"exports","paths":["src/a.ts"],"reason":"..."}')}`,
      }),
    ]);
  });

  it('keeps the one entry of a message that already names it', () => {
    const named = finding('files', {
      tool: 'dead-code',
      message: `The base message. ${route('{"rule":"files","paths":["src/**"],"reason":"..."}')}`,
    });
    expect(withExceptionRoutes([named])).toEqual([named]);
  });
});

describe('routes limited to listed rules', () => {
  const finding = (rule: string) => ({
    tool: 't',
    rule,
    path: 'a.ts',
    identity: 'i',
    classification: 'enforceable',
    message: 'Fix it.',
  });

  it('adds the exception sentence to the listed rules only', () => {
    const [listed, other] = withExceptionRoutes([finding('a'), finding('b')], ['a']);

    expect(listed?.message).not.toBe('Fix it.');
    expect(other?.message).toBe('Fix it.');
  });
});
