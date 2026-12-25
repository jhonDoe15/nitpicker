import { describe, expect, it } from 'vitest';
import { fn, klass, parameter, type Loose } from '../../test-support/spring-test-facts.mts';
import { annotation, invocation, memberScopes, reported } from './test-support/rule-facts.mts';

const TRANSACTIONAL = 'org.springframework.transaction.annotation.Transactional';
const VISIBILITY = 'SpringProxyMethodVisibility';

describe('constraints that make Spring proxy a validated method', () => {
  it('reads method, type-use and composed constraints', () => {
    const method = (name: string, line: number, overrides: Loose) =>
      fn(name, { owner: 'Orders', line, modifiers: ['final'], ...overrides });
    const found = reported(
      {
        classes: [
          klass('Orders', {
            annotations: [annotation('org.springframework.validation.annotation.Validated')],
          }),
          klass('Iban', {
            kind: 'annotation',
            annotations: [annotation('jakarta.validation.Constraint')],
          }),
        ],
        functions: [
          method('place', 2, {
            annotationEntries: [{ name: 'jakarta.validation.constraints.NotNull', arguments: [] }],
          }),
          method('tag', 3, {
            parameters: [
              parameter('names', 'List<@jakarta.validation.constraints.NotBlank String>'),
            ],
          }),
          method('pay', 4, {
            parameters: [
              parameter('account', 'String', {
                annotationEntries: [{ name: 'demo.Iban', arguments: [] }],
              }),
            ],
          }),
          method('log', 5, { parameters: [parameter('text', 'String', { type: undefined })] }),
        ],
      },
      { rules: [VISIBILITY] },
    );

    expect(found).toEqual(['2 Orders.place', '3 Orders.tag', '4 Orders.pay']);
  });
});

describe('classes that the Kotlin all-open plugin opens', () => {
  const marked = (name: string) => ({ name, arguments: [] });
  const facts = {
    imports: [],
    classes: [
      klass('Jobs', { open: true, line: 1 }),
      klass('Batch', { line: 2, annotations: [marked('demo.Open')] }),
    ],
    functions: [
      fn('run', { owner: 'Jobs', line: 3, annotationEntries: [marked(TRANSACTIONAL)] }),
      fn('retry', {
        owner: 'Jobs',
        line: 4,
        modifiers: ['open'],
        annotationEntries: [marked(TRANSACTIONAL)],
      }),
      fn('load', { owner: 'Batch', line: 5, annotationEntries: [marked(TRANSACTIONAL)] }),
    ],
  };

  it.each([
    { allOpen: { annotations: ['demo.Open'] }, expected: ['3 Jobs.run'] },
    { allOpen: { presets: ['spring'] }, expected: ['3 Jobs.run', '5 Batch.load'] },
  ])('opens what $allOpen names', ({ allOpen, expected }) => {
    expect(reported(facts, { rules: [VISIBILITY], manifest: { kotlinAllOpen: allOpen } })).toEqual(
      expected,
    );
  });
});

describe('self calls that join the running transaction', () => {
  it('compares the qualifier and propagation of both annotations', () => {
    const method = (name: string, ...args: Loose[]) =>
      fn(name, {
        owner: 'Ledger',
        annotationEntries: [{ name: TRANSACTIONAL, arguments: args }],
      });
    const found = reported(
      {
        classes: [klass('Ledger')],
        functions: [
          method('pay', { text: '"main"' }),
          method('book', { text: '"main"' }),
          method('audit', { text: '"other"' }),
          method('later', { name: 'propagation', text: 'pick()' }),
        ],
        scopes: memberScopes('Ledger', 'pay'),
        invocations: ['book', 'audit', 'later'].map((name, index) =>
          invocation(name, { line: index + 2 }),
        ),
      },
      { rules: ['SpringProxySelfCall'] },
    );

    expect(found).toEqual(['3 Ledger.pay.audit', '4 Ledger.pay.later']);
  });
});
