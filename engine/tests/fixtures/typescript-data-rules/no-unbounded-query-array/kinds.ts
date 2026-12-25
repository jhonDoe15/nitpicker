export enum Kind {
  Draft = 'draft',
  Sent = 'sent',
}
export type State = 'open' | 'closed';
export type Name = string;
export const LEVELS = ['low', 'high'] as const;
export const NAMES = ['a', 'b'];
export interface Filter {
  readonly kinds: readonly Kind[];
  readonly names: string[];
}
