export function encodeToken(value: string): string { return btoa(value); }
export const decodeToken = (text: string): string => atob(text);
export class Order {
  constructor(readonly total: number) {}
  toJson(): string { return String(this.total); }
  static fromJson(text: string): Order { return new Order(Number(text)); }
  private parseLine(): void {}
}
