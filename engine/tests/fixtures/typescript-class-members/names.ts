export abstract class Names {
  private 'quoted' = 1;
  private 'quoted read' = 1;
  private 12 = 1;
  private 1e21 = 1;
  private 0x10 = 1;
  private ['computed'] = 1;
  private [`template`] = 1;
  private [`template ${1}`] = 1;
  private [Symbol.iterator] = 1;
  private "" = 1;
  private declare declared: number;
  private optional?: number;
  private readonly annotated: { readonly inside: number } = { inside: 1 };
  private method(): number;
  private method(value?: number): number {
    return value ?? 1;
  }
  protected abstract open: number;
  read(): number {
    return this['quoted read'] + this[`twelve`] + this[16];
  }
}

export class Parameters {
  constructor(
    private plain: number,
    private readonly given: number = 1,
    private optional?: { a: number },
    readonly shown: number = 1,
    protected kept: number = 1,
    public open: number = 1,
    private used: number = 1,
    private usedByName: number = 1,
  ) {
    void usedByName;
  }
  read(): number {
    return this.used;
  }
}
