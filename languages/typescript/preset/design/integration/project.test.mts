import { afterEach, describe, expect, it } from 'vitest';
import type { Finding } from '../../../../../shared/values/findings.mts';
import { validateFacts } from '../../../../../shared/rules/facts/schema.mts';
import { createProject, factsOf, findingsOf, removeProject } from '../test-support/project.mts';

const roots: string[] = [];

function project(options: Parameters<typeof createProject>[0]) {
  const root = createProject(options);
  roots.push(root);
  return root;
}

afterEach(() => {
  for (const root of roots.splice(0)) {
    removeProject(root);
  }
});

describe('the language of a project', () => {
  it('produces facts for a JavaScript project that pass the schema', () => {
    const root = project({
      files: {
        'src/index.js':
          '/** @param {string} name */\nexport function greet(name) {\n  return name;\n}\n',
      },
    });
    const facts = factsOf(root);

    expect(() => {
      validateFacts(facts);
    }).not.toThrow();
    expect(facts.callables.map(({ id, params }) => ({ id, params }))).toEqual([
      { id: 'src/index.js#greet', params: [{ name: 'name', type: 'string' }] },
    ]);
  });

  it('finds nothing to report in a small well-formed JavaScript project', () => {
    const root = project({ files: { 'src/index.js': 'export const answer = 42;\n' } });

    expect(findingsOf(root, { preset: 'javascript' })).toEqual([]);
  });

  it('finds nothing to report in a small well-formed project', () => {
    const root = project({ files: { 'src/index.ts': 'export const answer = 42;\n' } });

    expect(findingsOf(root)).toEqual([]);
  });
});

const SESSION_CONTRACT = {
  protocols: [{ type: 'Session', open: ['open'], close: ['commit', 'rollback'], steps: ['write'] }],
};

function summaryOf(findings: readonly Finding[]) {
  return findings.map(({ rule, classification, path }) => ({ rule, classification, path }));
}

describe('the design rules over the facts of a fixture project', () => {
  it('reports every design signal the project shows', () => {
    const root = project({ fixture: 'signals' });

    expect(summaryOf(findingsOf(root))).toEqual([
      { rule: 'forwarding-chain', classification: 'descriptive', path: 'src/forward/outer.ts' },
      { rule: 'caller-protocol', classification: 'descriptive', path: 'src/model.ts' },
      { rule: 'disjoint-consumer-groups', classification: 'descriptive', path: 'src/model.ts' },
      { rule: 'foreign-state-decision', classification: 'descriptive', path: 'src/model.ts' },
      { rule: 'repeated-policy-decision', classification: 'descriptive', path: 'src/model.ts' },
      { rule: 'data-clump', classification: 'descriptive', path: 'src/net/client.ts' },
      { rule: 'context-threading', classification: 'descriptive', path: 'src/threading/start.ts' },
    ]);
  });

  it('skips only the API-shape rules for the types a published package exports', () => {
    const root = project({ fixture: 'signals', manifest: { name: 'lib', main: 'src/model.ts' } });

    expect(summaryOf(findingsOf(root))).toEqual([
      { rule: 'forwarding-chain', classification: 'descriptive', path: 'src/forward/outer.ts' },
      { rule: 'foreign-state-decision', classification: 'descriptive', path: 'src/model.ts' },
      { rule: 'repeated-policy-decision', classification: 'descriptive', path: 'src/model.ts' },
      { rule: 'data-clump', classification: 'descriptive', path: 'src/net/client.ts' },
      { rule: 'context-threading', classification: 'descriptive', path: 'src/threading/start.ts' },
    ]);
  });

  it('enforces a protocols contract at the open that is never closed', () => {
    const root = project({ fixture: 'signals' });
    const protocolFindings = findingsOf(root, SESSION_CONTRACT).filter(
      ({ rule }) => rule === 'caller-protocol' || rule === 'protocol-contract',
    );

    expect(summaryOf(protocolFindings)).toEqual([
      { rule: 'protocol-contract', classification: 'enforceable', path: 'src/jobs/export-job.ts' },
      { rule: 'caller-protocol', classification: 'descriptive', path: 'src/model.ts' },
    ]);
  });

  it('does not report an open whose function returns the session it opened', () => {
    const root = project({ fixture: 'signals' });
    const unclosed = findingsOf(root, SESSION_CONTRACT).filter(
      ({ rule }) => rule === 'protocol-contract',
    );

    expect(unclosed.map(({ identity }) => identity)).toEqual([
      'src/jobs/export-job.ts#leaky|session|unclosed:open',
    ]);
  });

  it('reports a private field changed through the value a member returns', () => {
    const root = project({ fixture: 'flow' });

    expect(summaryOf(findingsOf(root))).toEqual([
      {
        rule: 'mutable-state-escape',
        classification: 'enforceable',
        path: 'src/state/mutations.ts',
      },
      {
        rule: 'mutable-state-escape',
        classification: 'enforceable',
        path: 'src/state/mutations.ts',
      },
      {
        rule: 'mutable-state-escape',
        classification: 'enforceable',
        path: 'src/state/mutations.ts',
      },
    ]);
  });

  it('runs the rules on a JavaScript project, typed through JSDoc', () => {
    const root = project({
      files: {
        'src/model/cart.js': [
          'export class Cart {',
          '  /** @type {string[]} */',
          '  #items = [];',
          '  /** @returns {string[]} */',
          '  lines() {',
          '    return this.#items;',
          '  }',
          '}',
          '',
        ].join('\n'),
        'src/checkout/pay.js': [
          "import { Cart } from '../model/cart.js';",
          '/** @param {Cart} cart */',
          'export function pay(cart) {',
          "  cart.lines().push('x');",
          '}',
          '',
        ].join('\n'),
      },
    });

    expect(summaryOf(findingsOf(root, { preset: 'javascript' }))).toEqual([
      { rule: 'mutable-state-escape', classification: 'enforceable', path: 'src/checkout/pay.js' },
    ]);
  });

  it.each(['types', 'callables', 'decisions'])(
    'reports nothing for the %s fixture, which shows no signal',
    (fixture) => {
      expect(findingsOf(project({ fixture }))).toEqual([]);
    },
  );
});
