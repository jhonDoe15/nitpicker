export class Wizard { private readonly steps = [{ id: 'a' }, { id: 'b' }]; names(xs: X[]) { return xs.map((x) => this.steps.find((s) => s.id === x.step)); } }
