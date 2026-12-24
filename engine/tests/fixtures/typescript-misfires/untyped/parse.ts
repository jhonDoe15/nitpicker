import { readFileSync } from 'node:fs';
import { run, valueOr as orElse } from './support';

export function wrapped(file: string) {
  return orElse(() => JSON.parse(readFileSync(file, 'utf8')));
}

export function unguardedWrapper(file: string) {
  return run(() => JSON.parse(readFileSync(file, 'utf8')));
}

export function asyncCallback(file: string) {
  return orElse(async () => JSON.parse(readFileSync(file, 'utf8')));
}

function onlyCaught(file: string) {
  return JSON.parse(readFileSync(file, 'utf8'));
}

export function calls(file: string) {
  try {
    return onlyCaught(file);
  } catch {
    return 1;
  }
}

const awaited = async (file: string) => JSON.parse(readFileSync(file, 'utf8'));

export async function waits(file: string) {
  try {
    return await awaited(file);
  } catch {
    return 1;
  }
}

function sometimes(file: string) {
  return JSON.parse(readFileSync(file, 'utf8'));
}

export function both(file: string) {
  try {
    sometimes(file);
  } catch {
    return 1;
  }
  return sometimes(file);
}

export function exported(file: string) {
  return JSON.parse(readFileSync(file, 'utf8'));
}

export function callsExported(file: string) {
  try {
    return exported(file);
  } catch {
    return 1;
  }
}

export function shadowed(valueOr: (run: () => unknown) => unknown, file: string) {
  return valueOr(() => JSON.parse(readFileSync(file, 'utf8')));
}

export default function safe<T>(run: () => T) {
  try {
    return run();
  } catch {
    return undefined;
  }
}

export function defaulted(file: string) {
  return safe(() => JSON.parse(readFileSync(file, 'utf8')));
}

function rethrown(file: string) {
  return JSON.parse(readFileSync(file, 'utf8'));
}

export function passesOn(file: string) {
  try {
    return rethrown(file);
  } catch (error) {
    throw error;
  }
}
