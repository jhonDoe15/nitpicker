import { z } from 'zod';
import * as v from 'valibot';
import { parse as vparse, parser } from 'valibot';
import Joi from 'joi';
const schema = z.object({ a: z.string() });
export function isUser(value: unknown): value is User {
  return typeof value === 'object' && value !== null && 'name' in value;
}
export function isRecord(value: Record<string, Record<string, unknown>>): value is X { return true; }
export function isEmpty(value: {}): value is X { return true; }
export function isObj(value: (object)): value is X { return true; }
export function isTyped(value: string | number): value is string { return true; }
export function asserts(value: any): asserts value is X {}
export function assertsBare(value: unknown): asserts value {}
export const arrow = (input: unknown): input is X => true;
export class Guard {
  is(this: Guard, value: unknown): value is X { return true; }
  check(): this is Other { return true; }
}
type Fn = (value: unknown) => value is X;
interface I { guard(value: unknown): value is X }
function defaulted(value: unknown = 1): value is X { return true; }
function narrow(input: unknown, typed: { a: 1 }, plain) {
  if (typeof input === 'object') {}
  if ('object' !== typeof input) {}
  if ('key' in input) {}
  if (typeof typed === 'object') {}
  if (typeof plain == 'object') {}
  if (typeof input === 'string') {}
  if (1 in input) {}
  const local: unknown = input;
  if (typeof local === 'object') {}
  let paren: (unknown);
  if ('x' in paren) {}
}
function errors(error: unknown) {
  if (error instanceof Error && 'code' in error) {}
  if (!(error instanceof HttpError) || 'code' in error) {}
  if (!(error instanceof Error)) { return; }
  if ('code' in error) {}
}
function errors2(error: unknown) {
  const isError = error instanceof TypeError;
  if (isError && typeof error === 'object') {}
  switch (true) {
    case error instanceof RangeException:
      if ('x' in error) {}
  }
  return error instanceof Error ? 'm' in error : 'n' in error;
}
function errors3(error: unknown) {
  if (!(error instanceof Error)) {
    throw error;
  }
  if ('stack' in error) {}
}
function guarded(value: unknown): value is X {
  return typeof value === 'object';
}
export function load(text: string): unknown;
export function load(text: string): unknown { return 1; }
function other(a: string): string;
function other(a: string): any { return a; }
function nested() {
  function inner(): number;
  function inner(): unknown { return 1; }
}
const one = JSON.parse(text);
const two = schema.parse(JSON.parse(text));
const three = z.object({}).safeParse(JSON.parse(text) as unknown);
const raw = JSON.parse(text);
const four = schema.parse(raw);
const five = JSON.parse(JSON.stringify(value));
const six = v.parse(schema, JSON.parse(text));
const seven = vparse(schema, JSON.parse(text));
const parseIt = parser(schema);
const eight = parseIt(JSON.parse(text));
const nine = Joi.attempt(JSON.parse(text), joiSchema);
const ten = joiSchema.validate(JSON.parse(text));
const eleven = thing.validate(JSON.parse(text));
const { safeParse } = schema;
const twelve = safeParse(JSON.parse(text));
const thirteen = await JSON.parse(text);
const fourteen = JSON['parse'](text);
const fifteen = JSON?.parse(text);
const bound = schema.parse.bind(schema);
const sixteen = bound(JSON.parse(text));
