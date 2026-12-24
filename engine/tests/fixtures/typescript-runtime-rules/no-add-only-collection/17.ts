export class Templates {
  static readonly compiled = new Map<string, number>();

  static compile(key: string): void {
    this.compiled.set(key, key.length);
  }
}
