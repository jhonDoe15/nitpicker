import { Level } from './types';
import type { Channel, Message, Order, Shape, Status } from './types';

declare function open(): void;
declare function close(): void;

export function elseBranch(order: Order): string {
  if (order.status === 'open') {
    return 'Open';
  } else if (order.status === 'paid') {
    return 'Paid';
  } else { // falls here
    return '';
  }
}

export function earlyReturns(status: Status): number {
  if (status === 'open') return 1;
  if (status === 'paid') {
    return 2;
  }
  return 0; // falls here
}

export function conditional(order: Order): string {
  return order.status === 'open'
    ? 'blue'
    : order.status === 'paid'
      ? 'green'
      : 'grey'; // falls here
}

export function noElse(message: Message): void {
  if (message.type === 'opened') { // falls here
    open();
  } else if (message.type === 'closed') {
    close();
  }
}

export function objectKind(shape: Shape): number {
  switch (shape.kind) {
    case 'circle':
      return shape.radius;
    case 'square':
      return shape.side;
    default: // falls here
      return 0;
  }
}

export function objectKindChain(shape: Shape): number {
  if (shape.kind === 'circle') return shape.radius;
  if (shape.kind === 'square') return shape.side;
  return 0; // falls here
}

export function takenApart({ status, total }: Order): number {
  if (status === 'open') {
    return total;
  } else if ('paid' === status) {
    return -total;
  }
  return 0; // falls here
}

export function enumChain(level: Level | undefined): string {
  if (level === undefined) return 'none';
  if (level === Level.Low) return 'low';
  if (level === Level.High) return 'high';
  return ''; // falls here
}

export function twoInOneArm(channel: Channel): number {
  if (channel === 'mail' || channel === 'chat') {
    return 1;
  } else if (channel === 'phone') {
    return 5;
  } else { // falls here
    return 0;
  }
}

export function textHoldsTheName(c: Channel): string {
  switch (c) {
    case 'mail':
      return 'a';
    case 'phone':
      return 'b';
    case 'chat':
      return 'd';
    default: // falls here
      return 'c';
  }
}
