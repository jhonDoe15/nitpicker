export class Templates {
  private static readonly compiled = new Map<string, number>();

  static register(key: string): void {
    Templates.compiled.set(key, key.length);
  }
}
