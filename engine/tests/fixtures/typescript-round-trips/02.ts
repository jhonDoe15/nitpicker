function encode(value: string): string { return value; }
export function decode(text: string): string { return encode(text); }
export abstract class Codec {
  abstract serialize(): string;
  abstract deserialize(text: string): void;
}
export function to(value: string): string { return value; }
export function from(value: string): string { return value; }
export function parseDate(text: string): string { return text; }
export function formatTime(value: string): string { return value; }
