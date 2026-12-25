import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../no-accumulator-concat.mts';
import { reported, silent } from '../costly-forms/forms/test-support/marked-cases.mts';

const tester = typescriptRuleTester();
const copied = (name: string, copy: string) => ({ messageId: 'loopCopy', data: { name, copy } });
const bytes = (name: string) => ({ messageId: 'joinBytes', data: { name } });

tester.run('no-accumulator-concat: a map or set copied to add one entry', rule, {
  valid: [
    silent(
      'each turn keeps its own snapshot',
      `export function history(events: Event[]) {
  let state = new Map<string, Event>();
  const states = [];
  for (const event of events) {
    const next = new Map(state);
    next.set(event.key, event);
    states.push(next);
    state = next;
  }
  return states;
}`,
    ),
    silent(
      'one copy before the loop',
      `export function merged(base: Map<string, number>, orders: Order[]) {
  const all = new Map(base);
  for (const order of orders) all.set(order.id, order.total);
  return all;
}`,
    ),
    silent(
      'a set of the element',
      `export function tags(users: User[]) {
  let last = new Set<string>();
  for (const user of users) last = new Set(user.tags);
  return last;
}`,
    ),
  ],
  invalid: [
    reported(
      'a new map that replaces the old one',
      `export function totals(orders: Order[]) {
  let result = new Map<string, number>();
  for (const order of orders) {
    const next = «new Map(result);
    next.set(order.userId, order.total);
    result = next;
  }
  return result;
}`,
      copied('result', 'new Map'),
    ),
    reported(
      'a new set in one expression',
      `export function buyers(orders: Order[]) {
  let seen = new Set<string>();
  for (const order of orders) seen = «new Set(seen).add(order.userId);
  return seen;
}`,
      copied('seen', 'new Set'),
    ),
    reported(
      'a list joined into a property',
      `export class Batch {
  private items: Order[] = [];
  addAll(groups: Order[][]) {
    for (const group of groups) «this.items = this.items.concat(group);
  }
}`,
      { messageId: 'loopConcat', data: { name: 'this.items' } },
    ),
  ],
});

tester.run('no-accumulator-concat: bytes joined for every chunk', rule, {
  valid: [
    silent(
      'the chunks are joined once',
      `export async function body(stream: AsyncIterable<Buffer>) {
  const chunks = [];
  for await (const chunk of stream) chunks.push(chunk);
  return Buffer.concat(chunks);
}`,
    ),
    silent(
      'a parser cuts off what it has read',
      `export function frames(stream: Readable, emit: Emit) {
  let rest = Buffer.alloc(0);
  stream.on('data', (chunk: Buffer) => {
    rest = Buffer.concat([rest, chunk]);
    while (rest.length >= 4) {
      emit(rest.subarray(0, 4));
      rest = rest.subarray(4);
    }
  });
}`,
    ),
    silent(
      'a parser starts again after every message',
      `export function messages(stream: Readable, emit: Emit) {
  let rest = Buffer.alloc(0);
  stream.on('data', (chunk: Buffer) => {
    rest = Buffer.concat([rest, chunk]);
    if (rest.at(-1) !== 10) return;
    emit(rest);
    rest = Buffer.alloc(0);
  });
}`,
    ),
    silent(
      'a few parts with a fixed number',
      `export function packet(head: Buffer, body: Buffer) {
  let data = Buffer.alloc(0);
  for (const part of [head, body]) data = Buffer.concat([data, part]);
  return data;
}`,
    ),
    silent(
      'each chunk gets the same start',
      `export async function framed(stream: AsyncIterable<Buffer>, head: Buffer, send: Send) {
  for await (const chunk of stream) send(Buffer.concat([head, chunk]));
}`,
    ),
  ],
  invalid: [
    reported(
      'in a loop over a stream',
      `export async function body(stream: AsyncIterable<Buffer>) {
  let data = Buffer.alloc(0);
  for await (const chunk of stream) data = «Buffer.concat([data, chunk]);
  return data;
}`,
      bytes('data'),
    ),
    reported(
      'in a listener for data',
      `export function body(stream: Readable, done: Done) {
  let data = Buffer.alloc(0);
  stream.on('data', (chunk: Buffer) => {
    data = «Buffer.concat([data, chunk]);
  });
  stream.on('end', () => done(data));
}`,
      bytes('data'),
    ),
    reported(
      'into a field of the class',
      `export class Receiver {
  private data = Buffer.alloc(0);
  listen(stream: Readable) {
    stream.on('data', (chunk: Buffer) => {
      this.data = «Buffer.concat([this.data, chunk]);
    });
  }
}`,
      bytes('this.data'),
    ),
  ],
});
