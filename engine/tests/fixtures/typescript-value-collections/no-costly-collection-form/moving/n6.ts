class A { #kinds = [{ id: 'a' }, { id: 'b' }]; f(xs: X[]) { for (const x of xs) for (const k of this.#kinds) { if (k.id === x.id) use(k); } } }
