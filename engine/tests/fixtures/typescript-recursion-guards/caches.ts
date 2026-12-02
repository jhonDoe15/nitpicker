const cache = new Map();
const inProgress = new Set();

export function typeOf(node) {
  const known = cache.get(node);
  if (known !== undefined) return known;
  if (!inProgress.add(node)) return 'unknown';
  try {
    const found = node.args.map((arg) => typeOf(arg));
    cache.set(node, found);
    return found;
  } finally {
    inProgress.delete(node);
  }
}

export function viaHelper(node) {
  if (inProgress.has(node)) {
    return 'unknown';
  }
  inProgress.add(node);
  const found = compute(node);
  inProgress.delete(node);
  cache.set(node, found);
  return found;
}
function compute(node) {
  return node.args.map(viaHelper);
}

export function marked(node, partial = { hit: false }) {
  if (!inProgress.add(node)) {
    partial.hit = true;
    return 'unknown';
  }
  const found = node.args.map((arg) => marked(arg, partial));
  if (!partial.hit) cache.set(node, found);
  return found;
}

export function marksProvisionalName(node) {
  if (!inProgress.add(node)) return 'unknown';
  const provisionalAnswer = node.args.map(marksProvisionalName);
  cache.set(node, provisionalAnswer);
  return provisionalAnswer;
}

export function writeFirst(node) {
  cache.set(node, 'pending');
  if (!inProgress.add(node)) return 'unknown';
  return node.args.map(writeFirst);
}

export function notRecursive(node) {
  if (!inProgress.add(node)) return 'unknown';
  const found = combine(node);
  cache.set(node, found);
  return found;
}
function combine(node) {
  return node.kind;
}

export function guardNotReturning(node) {
  if (!inProgress.add(node)) {
    log(node);
  }
  cache.set(node, 1);
  return node.args.map(guardNotReturning);
}

export class Typer {
  seen = new Set();
  memo = new Map();
  typeOf(node) {
    if (this.seen.has(node)) return 'unknown';
    this.seen.add(node);
    const found = node.args.map((arg) => this.typeOf(arg));
    this.memo.set(node, found);
    return found;
  }
}
