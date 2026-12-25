import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { pythonUsable } from '../../metrics/test-support/metrics-project.mts';
import { designRulesOf } from '../../../../shared/project-rules/design/design-rules.mts';
import { sharedFactFindings } from '../../../../shared/rules/facts/evaluate.mts';
import { designFacts, designFactsIn } from './test-support/design-harness.mts';
import type { DesignFacts } from './test-support/design-fact-types.mts';

type FindingRow = {
  readonly rule: string;
  readonly path: string;
  readonly identity: string;
  readonly classification: string;
};
const factFindings: (facts: DesignFacts, options: object) => FindingRow[] = sharedFactFindings;

const DESCRIPTIVE = 'descriptive';
const PROTOCOL = {
  type: 'Session',
  open: ['begin'],
  close: ['commit', 'rollback'],
  steps: ['write'],
};

function findingRows(fixture: string, policy: Readonly<Record<string, unknown>> = {}) {
  const findings = factFindings(designFacts(fixture), {
    language: 'python',
    analyzerName: 'python',
    policy,
    rules: designRulesOf('python'),
  });
  return findings.map(({ rule, path, identity, classification }) => [
    rule,
    path,
    identity,
    classification,
  ]);
}

describe.skipIf(!pythonUsable())('the shared design rules over Python facts', () => {
  it('reports each report-only design signal of a small multi-module project', () => {
    expect(findingRows('rules')).toEqual([
      ['context-threading', 'shop/api.py', 'shop/api.py#submit#ctx', DESCRIPTIVE],
      [
        'forwarding-chain',
        'shop/api.py',
        'shop/api.py#handle>shop/orders.py#process>shop/billing.py#charge',
        DESCRIPTIVE,
      ],
      ['data-clump', 'shop/billing.py', 'city: str, street: str, zip_code: str', DESCRIPTIVE],
      ['disjoint-consumer-groups', 'shop/model.py', 'shop/model.py#Catalog', DESCRIPTIVE],
      [
        'foreign-state-decision',
        'shop/model.py',
        'shop/model.py#Account|balance,tier',
        DESCRIPTIVE,
      ],
      ['repeated-policy-decision', 'shop/model.py', 'shop/model.py#Status|OPEN,PAID', DESCRIPTIVE],
    ]);
  });

  it('counts a property in a foreign decision only when it returns a stored attribute', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-design-properties-'));
    writeFileSync(
      path.join(root, 'model.py'),
      [
        'class Account:',
        '    def __init__(self, tier, balance):',
        '        self._tier = tier',
        '        self._balance = balance',
        '',
        '    @property',
        '    def tier(self):',
        '        return self._tier',
        '',
        '    @property',
        '    def balance(self):',
        '        "The stored balance."',
        '        return self._balance',
        '',
        '    @property',
        '    def overdrawn(self):',
        '        return self._balance < 0',
        '',
        '    def charge(self, amount):',
        '        self._balance -= amount',
      ].join('\n'),
    );
    writeFileSync(
      path.join(root, 'policy.py'),
      [
        'from model import Account',
        '',
        '',
        'def premium(account: Account):',
        "    return 1 if account.tier == 'gold' and account.balance > 0 else 0",
        '',
        '',
        'def upgrade(account: Account):',
        "    return 2 if account.tier == 'gold' and account.balance > 9 else 0",
        '',
        '',
        'def warn(account: Account):',
        "    return 3 if account.tier == 'gold' and account.overdrawn else 0",
        '',
        '',
        'def block(account: Account):',
        "    return 4 if account.tier == 'gold' and account.overdrawn else 0",
      ].join('\n'),
    );
    const found = factFindings(designFactsIn(root), {
      language: 'python',
      analyzerName: 'python',
      policy: {},
      rules: designRulesOf('python'),
    });
    rmSync(root, { recursive: true, force: true });

    expect(
      found.filter(({ rule }) => rule === 'foreign-state-decision').map(({ identity }) => identity),
    ).toEqual(['model.py#Account|balance,tier']);
  });

  it('fails each caller that mutates a private field through a returned value', () => {
    expect(findingRows('mutation')).toEqual(
      (
        [
          ['aliased', 'Inventory.lines', 'extend'],
          ['attribute_assignment', 'Inventory.lines', 'assign'],
          ['augmented', 'Inventory.lines', '+='],
          ['awaited', 'Inventory.fetch', 'append'],
          ['class_state', 'Registry.known', 'append', 'registry.py'],
          ['defaulted', 'Inventory.lines', 'append'],
          ['direct', 'Inventory.lines', 'append'],
          ['first_change_wins', 'Inventory.lines', 'sort'],
          ['module_state', 'cache', 'append', 'cache.py'],
          ['module_state', 'peek', 'append', 'cache.py'],
          ['property_mutation', 'Inventory.view', 'append'],
          ['subscript_assignment', 'Inventory.index', 'assign'],
          ['walrus', 'Inventory.lines', 'append'],
        ] satisfies [string, string, string, string?][]
      ).map(([caller, member, change, file = 'inventory.py']) => [
        'mutable-state-escape',
        'client.py',
        `client.py#${caller}>${file}#${member}:${change}`,
        'enforceable',
      ]),
    );
  });

  it('fails an unclosed protocol and an early step, not a step on the other arm of the open', () => {
    expect(findingRows('lifecycle', { protocols: [PROTOCOL] })).toEqual(
      (
        [
          ['early', 'early:write'],
          ['manual', 'unclosed:begin'],
          ['never_called', 'unclosed:begin'],
          ['not_cleanup', 'unclosed:begin'],
          ['unstacked', 'unclosed:begin'],
        ] satisfies [string, string][]
      ).map(([caller, violation]) => [
        'protocol-contract',
        'db/usage.py',
        `db/usage.py#${caller}|session|${violation}`,
        'enforceable',
      ]),
    );
  });

  it('applies a contract on a Protocol to a subclass that inherits the open and overrides the close', () => {
    const closer = { type: 'Closer', open: ['open'], close: ['close'] };
    expect(findingRows('hierarchy', { protocols: [closer] })).toEqual([
      [
        'protocol-contract',
        'store/impl.py',
        'store/impl.py#leak|target|unclosed:open',
        'enforceable',
      ],
    ]);
  });
});
