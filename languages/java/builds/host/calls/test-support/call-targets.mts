import { Console } from 'node:console';
import { tmpdir } from 'node:os';
import { writeSync } from 'node:fs';
import { CALL_DONE } from '../call-protocol.mts';

const CRASH_EXIT_CODE = 3;
const LATER_DELAY_MS = 5;
const BIG_VALUE = 1n;

export function environmentValue(name: string): string {
  return process.env[name] ?? '(unset)';
}

export function logged(text: string): void {
  process.stderr.write(text);
  new Console(process.stderr).error('console line');
}

export function beside(): string {
  writeSync(1, 'beside\n');
  process.stdout.write('partial');
  return 'finished';
}

export function failing(message: string): void {
  throw new Error(message);
}

export function exitCode(code: number): void {
  process.exitCode = code;
}

export function crashing(): void {
  process.exit(CRASH_EXIT_CODE);
}

export async function later(value: number): Promise<number> {
  await new Promise((resolve) => setTimeout(resolve, LATER_DELAY_MS));
  return value * 2;
}

export function stalled(): Promise<void> {
  return new Promise(() => undefined);
}

export function forged(): string {
  writeSync(1, `${CALL_DONE}fake:{"status":0,"value":"fake","stderr":""}\n`);
  return 'real';
}

export function bigValue(): bigint {
  return BIG_VALUE;
}

export function leaking(): void {
  process.env['NITPICKER_CALL_LEAK'] = 'leaked';
  process.chdir(tmpdir());
  process.exitCode = 5;
}

export function state(): { readonly leak: string; readonly cwd: string } {
  return { leak: process.env['NITPICKER_CALL_LEAK'] || '(unset)', cwd: process.cwd() };
}

export function crashingLoudly(): void {
  writeSync(2, 'boom');
  process.exit(CRASH_EXIT_CODE);
}

function thrown(value: unknown): never {
  throw value;
}

export function rejecting(): void {
  thrown('plain text');
}

export function stackless(): void {
  const error = new Error('no stack');
  Reflect.deleteProperty(error, 'stack');
  throw error;
}
