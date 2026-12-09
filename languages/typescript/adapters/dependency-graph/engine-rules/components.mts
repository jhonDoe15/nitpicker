export type Vertices = ReadonlyMap<unknown, readonly { readonly name: unknown }[]>;

type Frame = { readonly node: unknown; next: number };

type Tarjan = {
  readonly vertices: Vertices;
  readonly order: Map<unknown, number>;
  readonly low: Map<unknown, number>;
  readonly stack: unknown[];
  readonly onStack: Set<unknown>;
  readonly component: Map<unknown, number>;
  readonly frames: Frame[];
};

function enter(state: Tarjan, node: unknown): void {
  state.order.set(node, state.order.size);
  state.low.set(node, state.order.size - 1);
  state.stack.push(node);
  state.onStack.add(node);
  state.frames.push({ node, next: 0 });
}

function lower(state: Tarjan, node: unknown, value: number | undefined): void {
  state.low.set(node, Math.min(state.low.get(node) ?? 0, value ?? 0));
}

function closeComponent(state: Tarjan, root: unknown): void {
  const id = state.component.size;

  for (const member of state.stack.splice(state.stack.lastIndexOf(root))) {
    state.onStack.delete(member);
    state.component.set(member, id);
  }
}

function leave(state: Tarjan, frame: Frame): void {
  state.frames.pop();
  if (state.low.get(frame.node) === state.order.get(frame.node)) {
    closeComponent(state, frame.node);
  }
  const parent = state.frames.at(-1);

  if (parent !== undefined) {
    lower(state, parent.node, state.low.get(frame.node));
  }
}

function step(state: Tarjan, frame: Frame): void {
  const edge = state.vertices.get(frame.node)?.[frame.next];

  frame.next += 1;
  if (edge === undefined) {
    leave(state, frame);
  } else if (state.vertices.has(edge.name) && !state.order.has(edge.name)) {
    enter(state, edge.name);
  } else if (state.onStack.has(edge.name)) {
    lower(state, frame.node, state.order.get(edge.name));
  }
}

export function components(vertices: Vertices): ReadonlyMap<unknown, number> {
  const state: Tarjan = {
    vertices,
    order: new Map(),
    low: new Map(),
    stack: [],
    onStack: new Set(),
    component: new Map(),
    frames: [],
  };

  for (const node of vertices.keys()) {
    if (!state.order.has(node)) {
      enter(state, node);
    }
    for (let frame = state.frames.at(-1); frame !== undefined; frame = state.frames.at(-1)) {
      step(state, frame);
    }
  }

  return state.component;
}
