export type Status =
  | 'held' // added
  | 'open'
  | 'paid';

export type Channel =
  | 'fax' // added
  | 'mail'
  | 'phone'
  | 'chat';

export enum Level {
  Trace, // added
  Low,
  High,
}

export interface Oval {
  kind: 'oval';
  wide: number;
}

export interface Circle {
  kind: 'circle';
  radius: number;
}

export interface Square {
  kind: 'square';
  side: number;
}

export type Shape =
  | Oval // added
  | Circle
  | Square;

export type Message =
  | { type: 'moved'; to: number } // added
  | { type: 'opened'; at: number }
  | { type: 'closed' };

export interface Order {
  status: Status;
  total: number;
}
