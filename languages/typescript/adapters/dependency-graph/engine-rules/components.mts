export type Vertices = ReadonlyMap<unknown, readonly { readonly name: unknown }[]>;

type Frame = { readonly node: unknown; readonly index: number; low: number; next: number };

type Tarjan = {
  readonly vertices: Vertices;
  readonly order: Map<unknown, number>;
  readonly stack: unknown[];
  readonly onStack: Map<unknown, number>;
  readonly component: Map<unknown, number>;
  readonly frames: Frame[];
};

function enter(state: Tarjan, node: unknown): void {
  const index = state.order.size;

  state.order.set(node, index);
  state.stack.push(node);
  state.onStack.set(node, index);
  state.frames.push({ node, index, low: index, next: 0 });
}

function lower(frame: Frame, value: number): void {
  frame.low = Math.min(frame.low, value);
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
  if (frame.low === frame.index) {
    closeComponent(state, frame.node);
  }
  const parent = state.frames.at(-1);

  if (parent !== undefined) {
    lower(parent, frame.low);
  }
}

function step(state: Tarjan, frame: Frame): void {
  const edge = state.vertices.get(frame.node)?.[frame.next];
  const seen = state.onStack.get(edge?.name);

  frame.next += 1;
  if (edge === undefined) {
    leave(state, frame);
  } else if (state.vertices.has(edge.name) && !state.order.has(edge.name)) {
    enter(state, edge.name);
  } else if (seen !== undefined) {
    lower(frame, seen);
  }
}

export function components(vertices: Vertices): ReadonlyMap<unknown, number> {
  const state: Tarjan = {
    vertices,
    order: new Map(),
    stack: [],
    onStack: new Map(),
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
