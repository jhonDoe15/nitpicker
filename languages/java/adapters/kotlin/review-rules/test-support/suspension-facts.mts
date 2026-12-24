import type { FileFacts } from './facts.mts';
import { run } from './facts.mts';
import type { Loose } from './loose-facts.mts';
import { file, fn, klass, parameter, property } from './loose-facts.mts';
import { suspendedUpdateFindings } from '../main/suspension/suspended-updates.mts';

export const suspendFun = (name: string, owner = 'Ledger', overrides: Loose = {}) =>
  fn(name, { owner, modifiers: ['suspend'], ...overrides });
export const plainFun = (name: string, owner = 'Ledger') => fn(name, { owner });
export const call = (name: string, receiver: Loose = { kind: 'none' }) => ({
  k: 'call',
  name,
  receiver,
});
export const read = (name: string, viaThis = false) => ({ k: 'read', name, viaThis });
export const scopes = (extra: Loose[] = [], supers: string[] = []) => [
  { k: 'fun', name: 'add' },
  { k: 'class', name: 'Ledger', qualified: 'Ledger', supers, visibility: 'public' },
  ...extra,
];
export const update = (value: unknown[], overrides: Loose = {}) => ({
  line: 9,
  operator: '+=',
  target: 'total',
  viaThis: false,
  value,
  branching: false,
  locals: [],
  scopes: scopes(),
  ...overrides,
});
export const ledger = (overrides = {}) =>
  file({
    classes: [
      klass('Ledger', {
        primaryParameters: [parameter('repository', 'Repository', { property: 'val' })],
      }),
    ],
    properties: [property('total', 'Ledger', { var: true })],
    functions: [suspendFun('add'), suspendFun('load')],
    updates: [update([call('load')])],
    topLevelProperties: [],
    ...overrides,
  });
export const findingsFor = (files: FileFacts[], declaredIn: FileFacts[] = files) =>
  run(suspendedUpdateFindings, files, { declaredIn });
