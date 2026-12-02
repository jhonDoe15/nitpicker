const shapesSeen = new Set();

function shapes(node) {
  return node.args.map((arg) => (arg.kind === 'call' ? resolveCall(arg) : resolveConstructor(arg)));
}

export function resolveCall(call) {
  if (!shapesSeen.add(call)) return undefined;
  try {
    return pick(call, shapes(call));
  } finally {
    shapesSeen.delete(call);
  }
}

export function resolveConstructor(created) {
  return pick(created, shapes(created));
}

export function resolveGuarded(created) {
  if (!shapesSeen.add(created)) return undefined;
  return pick(created, shapes(created));
}

export function resolveForwarding(created) {
  return resolveCall(created);
}

export function resolveSelf(created) {
  return resolveSelf(created.next);
}

export class Resolver {
  private readonly turns = new Map();
  call(node) {
    if ((this.turns.get(node) ?? 0) > 2) return undefined;
    this.turns.set(node, (this.turns.get(node) ?? 0) + 1);
    return this.args(node);
  }
  create(node) {
    return this.args(node);
  }
  args(node) {
    return node.args.map((arg) => (arg.isNew ? this.create(arg) : this.call(arg)));
  }
}

export class Late {
  setup() {
    this.visiting = new Set();
  }
  enter(node) {
    if (this.visiting.has(node)) return undefined;
    this.visiting.add(node);
    return this.walk(node);
  }
  open(node) {
    return this.walk(node);
  }
  walk(node) {
    return node.args.map((arg) => (arg.isNew ? this.open(arg) : this.enter(arg)));
  }
}

const passedSeen = new Set();
export function viaArgument(item) {
  if (!passedSeen.add(item)) return undefined;
  return item.args.map(visitEach);
}
export function entryViaArgument(item) {
  return item.args.map(visitEach);
}
function visitEach(arg) {
  return arg.kind === 'a' ? viaArgument(arg) : entryViaArgument(arg);
}

const notAGuard = [];
export function plainA(item) {
  notAGuard.push(item);
  return plainB(item);
}
export function plainB(item) {
  return plainA(item);
}
