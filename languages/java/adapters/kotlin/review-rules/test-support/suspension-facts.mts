import type { FileFacts, FunctionFact, RuleFinding } from './facts.mts';
import { run } from './facts.mts';
import type { Loose } from './loose-facts.mts';
import { file, fn, klass, parameter, property } from './loose-facts.mts';
import { suspendedUpdateFindings } from '../main/suspension/suspended-updates.mts';

const LEDGER = 'Ledger';

export function suspendFun(name: string, owner = LEDGER, overrides: Loose = {}): FunctionFact {
  return fn(name, { owner, modifiers: ['suspend'], ...overrides });
}

export function plainFun(name: string, owner = LEDGER): FunctionFact {
  return fn(name, { owner });
}

export function call(name: string, receiver: Loose = { kind: 'none' }): Loose {
  return { k: 'call', name, receiver };
}

export function read(name: string, viaThis = false): Loose {
  return { k: 'read', name, viaThis };
}

export function scopes(extra: Loose[] = [], supers: string[] = []): Loose[] {
  return [
    { k: 'fun', name: 'add' },
    { k: 'class', name: LEDGER, qualified: LEDGER, supers, visibility: 'public' },
    ...extra,
  ];
}

export function update(value: unknown[], overrides: Loose = {}): Loose {
  return {
    line: 9,
    operator: '+=',
    target: 'total',
    viaThis: false,
    value,
    branching: false,
    locals: [],
    scopes: scopes(),
    ...overrides,
  };
}

export function ledger(overrides: Loose = {}): FileFacts {
  return file({
    classes: [
      klass(LEDGER, {
        primaryParameters: [parameter('repository', 'Repository', { property: 'val' })],
      }),
    ],
    properties: [property('total', LEDGER, { var: true })],
    functions: [suspendFun('add'), suspendFun('load')],
    updates: [update([call('load')])],
    topLevelProperties: [],
    ...overrides,
  });
}

export function findingsFor(files: FileFacts[], declaredIn: FileFacts[] = files): RuleFinding[] {
  return run(suspendedUpdateFindings, files, { declaredIn });
}
