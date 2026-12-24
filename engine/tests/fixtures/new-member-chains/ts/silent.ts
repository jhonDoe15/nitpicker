import { Level } from './types';
import type { Channel, Message, Order, Shape, Status } from './types';

declare const logger: { warn(...parts: unknown[]): void };
declare function next(status: Status): Status;
declare function assertNever(value: never): never;

export function oneAgainstTheRest(order: Order): string {
  if (order.status === 'open') return 'blue';
  return 'grey';
}

export function someAgainstTheRest(channel: Channel): number {
  if (channel === 'mail') {
    return 1;
  } else if (channel === 'chat') {
    return 2;
  } else {
    return 0;
  }
}

export function throwsAtTheEnd(status: Status): number {
  if (status === 'open') return 1;
  if (status === 'paid') return 2;
  throw new Error('unknown status');
}

export function provenEmpty(shape: Shape): number {
  if (shape.kind === 'circle') return shape.radius;
  else if (shape.kind === 'square') return shape.side;
  else return assertNever(shape as never);
}

export function saysSo(message: Message): number {
  if (message.type === 'opened') return message.at;
  if (message.type === 'closed') return 0;
  logger.warn('unknown message', message);
  return -1;
}

export function usesTheValue(status: Status): string {
  if (status === 'open') return 'Open order';
  if (status === 'paid') return 'Paid order';
  return `Order (${status})`;
}

export function handledBefore(status: Status): number {
  if (status === ('held' as Status)) return 3;
  if (status === 'open') return 1;
  if (status === 'paid') return 2;
  return 0;
}

export function moreConditions(order: Order): number {
  if (order.status === 'open' && order.total > 10) {
    return 1;
  } else if (order.status === 'paid') {
    return 2;
  } else {
    return 0;
  }
}

export function twoValues(first: Order, second: Order): number {
  if (first.status === 'open') return 1;
  if (second.status === 'paid') return 2;
  return 0;
}

export function changedBetween(start: Status): number {
  let status = start;
  if (status === 'open') return 1;
  status = next(status);
  if (status === 'paid') return 2;
  return 0;
}

export function goesOnForAll(order: Order): number {
  let extra = 0;
  if (order.status === 'open') extra += 1;
  if (order.status === 'paid') extra += 2;
  return order.total + extra;
}

export function plainText(text: string): number {
  if (text === 'open') return 1;
  if (text === 'paid') return 2;
  return 0;
}

export function otherKind(event: { type: string }): number {
  if (event.type === 'opened') return 1;
  if (event.type === 'closed') return 2;
  return 0;
}

export function everyLevel(level: Level): string {
  return level === Level.Low ? 'low' : 'high';
}
