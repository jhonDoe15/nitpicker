export class Templates {
  private static readonly compiled = new Map<string, number>();

  static compile(key: string): void {
    Templates.compiled.set(key, key.length);
  }
}
