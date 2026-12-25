export class Templates {
  private static readonly compiled = new Map<string, number>();

  static compile(key: string): void {
    if (Templates.compiled.size < 100) {
      Templates.compiled.set(key, key.length);
    }
  }
}
