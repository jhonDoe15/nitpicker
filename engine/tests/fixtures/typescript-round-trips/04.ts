export const encodeName = ((value: string) => value) as (value: string) => string;
export const decodeName = ((text: string) => text) satisfies (text: string) => string;
export class Name {
  toString(): string { return "n"; }
  static fromString(text: string): Name { return new Name(); }
}
