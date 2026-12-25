class A { static readonly KINDS = [{ id: 'a' }, { id: 'b' }]; f(xs: X[]) { return xs.map((x) => A.KINDS.find((k) => k.id === x.id)); } }
