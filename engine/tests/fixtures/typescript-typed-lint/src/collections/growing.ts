export namespace Case0 {
  function packet(head: Buffer, body: Buffer) {
    let data = Buffer.alloc(0);
    for (const part of [head, body]) data = Buffer.concat([data, part]);
    return data;
  }
}

export namespace Case1 {
  class Batch {
    private items: Order[] = [];
    addAll(groups: Order[][]) {
      for (const group of groups) this.items = this.items.concat(group);
    }
  }
}

export namespace Case2 {
  function totals(orders: Order[]) {
    let result = new Map<string, number>();
    for (const order of orders) {
      const next = new Map(result);
      next.set(order.userId, order.total);
      result = next;
    }
    return result;
  }
}

export namespace Case3 {
  function buyers(orders: Order[]) {
    let seen = new Set<string>();
    for (const order of orders) seen = new Set(seen).add(order.userId);
    return seen;
  }
}

export namespace Case4 {
  function frames(stream: Readable, emit: Emit) {
    let rest = Buffer.alloc(0);
    stream.on('data', (chunk: Buffer) => {
      rest = Buffer.concat([rest, chunk]);
      while (rest.length >= 4) {
        emit(rest.subarray(0, 4));
        rest = rest.subarray(4);
      }
    });
  }
}

export namespace Case5 {
  function messages(stream: Readable, emit: Emit) {
    let rest = Buffer.alloc(0);
    stream.on('data', (chunk: Buffer) => {
      rest = Buffer.concat([rest, chunk]);
      if (rest.at(-1) !== 10) return;
      emit(rest);
      rest = Buffer.alloc(0);
    });
  }
}

export namespace Case6 {
  function tags(users: User[]) {
    let last = new Set<string>();
    for (const user of users) last = new Set(user.tags);
    return last;
  }
}

export namespace Case7 {
  async function framed(stream: AsyncIterable<Buffer>, head: Buffer, send: Send) {
    for await (const chunk of stream) send(Buffer.concat([head, chunk]));
  }
}

export namespace Case8 {
  function history(events: Event[]) {
    let state = new Map<string, Event>();
    const states = [];
    for (const event of events) {
      const next = new Map(state);
      next.set(event.key, event);
      states.push(next);
      state = next;
    }
    return states;
  }
}

export namespace Case9 {
  function body(stream: Readable, done: Done) {
    let data = Buffer.alloc(0);
    stream.on('data', (chunk: Buffer) => {
      data = Buffer.concat([data, chunk]);
    });
    stream.on('end', () => done(data));
  }
}

export namespace Case10 {
  async function body(stream: AsyncIterable<Buffer>) {
    let data = Buffer.alloc(0);
    for await (const chunk of stream) data = Buffer.concat([data, chunk]);
    return data;
  }
}

export namespace Case11 {
  class Receiver {
    private data = Buffer.alloc(0);
    listen(stream: Readable) {
      stream.on('data', (chunk: Buffer) => {
        this.data = Buffer.concat([this.data, chunk]);
      });
    }
  }
}

export namespace Case12 {
  function merged(base: Map<string, number>, orders: Order[]) {
    const all = new Map(base);
    for (const order of orders) all.set(order.id, order.total);
    return all;
  }
}

export namespace Case13 {
  async function body(stream: AsyncIterable<Buffer>) {
    const chunks = [];
    for await (const chunk of stream) chunks.push(chunk);
    return Buffer.concat(chunks);
  }
}

export namespace Appended {
  interface Store {
    items: number[];
  }
  function joined(state: Store, groups: number[][]) {
    for (const group of groups) state.items = state.items.concat(group);
  }
  class Held {
    private st: Store = { items: [] };
    run(groups: number[][]) {
      for (const group of groups) this.st.items = this.st.items.concat(group);
    }
  }
}
