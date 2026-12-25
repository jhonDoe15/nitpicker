export class Writes {
  #assigned = 1;
  #counted = 1;
  #stepped = 1;
  #taken = 1;
  #listed = 1;
  #rest: number[] = [];
  #defaulted = 1;
  #looped = 1;
  #keyed = '';
  #kept = 1;
  #stepKept = 1;
  private assigned = 1;
  private counted = 1;
  private stepped = 1;
  private taken = 1;
  private listed = 1;
  private rest: number[] = [];
  private defaulted = 1;
  private looped = 1;
  private keyed = 'a';
  private kept = 1;
  private stepKept = 1;
  private byKey = 1;
  private computedKey = 'a';
  write(given: Record<string, number>, many: number[]): number {
    this.#assigned = 1;
    this.#counted += 1;
    this.#stepped++;
    ({ x: this.#taken } = { x: 1 });
    [this.#listed] = many;
    [...this.#rest] = many;
    [this.#defaulted = 2] = many;
    for (this.#looped of many) many.length;
    for (this.#keyed in given) many.length;
    this.assigned = 1;
    this.counted += 1;
    this.stepped++;
    ({ x: this.taken } = { x: 1 });
    [this.listed] = many;
    [...this.rest] = many;
    [this.defaulted = 2] = many;
    for (this.looped of many) many.length;
    for (this.keyed in given) many.length;
    let other = 0;
    ({ [this.computedKey]: other } = given);
    const kept = (this.#kept += 1) + (this.kept += 1);
    return kept + this.#stepKept++ + this.stepKept++ + this['byKey'] + other;
  }
}

export class Accessors {
  get #read(): number {
    return 1;
  }
  set #written(value: number) {
    void value;
  }
  private get read(): number {
    return 1;
  }
  private set written(value: number) {
    void value;
  }
  private get pair(): number {
    return 1;
  }
  private set pair(value: number) {
    void value;
  }
  private accessor auto = 1;
  accessor #hidden = 1;
  private accessor idle = 1;
  use(): void {
    this.#written = 1;
    this.written = 1;
    this.auto = 1;
  }
}
