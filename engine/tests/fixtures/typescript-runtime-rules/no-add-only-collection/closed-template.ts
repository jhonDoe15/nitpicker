type Size = 'small' | 'large';
type Color = 1 | 2;

export class PlanStore {
  readonly #known = new Map<`${Size}-${Color}`, number>();

  open(key: `${Size}-${Color}`): void {
    this.#known.set(key, 1);
  }
}
