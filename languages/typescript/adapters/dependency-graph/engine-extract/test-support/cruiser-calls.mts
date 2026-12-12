import { fieldOf } from '../../../../../../shared/values/readers.mts';

export type CruiserCall = (...args: unknown[]) => unknown;

function isCall(value: unknown): value is CruiserCall {
  return typeof value === 'function';
}

export function callOf(module: unknown, name: string): CruiserCall {
  const member = fieldOf(module, name);
  if (!isCall(member)) {
    throw new TypeError(`dependency-cruiser has no ${name} function`);
  }
  return member;
}
