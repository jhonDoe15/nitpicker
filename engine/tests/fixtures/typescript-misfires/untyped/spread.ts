type Index = Map<string, Row[]>;
const read: (root: string) => Index = load;

export function returned(out: Index) {
  for (const [name, rows] of read('a')) {
    out.set(name, [...(out.get(name) ?? []), ...rows]);
  }
}

export function each(out: Index) {
  const more = new Map<string, Row[]>();
  more.forEach((rows, name) => {
    out.set(name, [...(out.get(name) ?? []), ...rows]);
  });
}

export function pairs(out: Index, more: [string, Row[]][]) {
  for (const [name, rows] of more) {
    out.set(name, [...(out.get(name) ?? []), ...rows]);
  }
}

export function nested(out: Index, all: Index[]) {
  for (const more of all) {
    for (const [name, rows] of new Map(more)) {
      out.set(name, [...(out.get(name) ?? []), ...rows]);
    }
  }
}

export function renamed(out: Index, more: Index) {
  for (const [id, rows] of more) {
    const name = id.slice(1);
    out.set(name, [...(out.get(name) ?? []), ...rows]);
  }
}

export function rekeyed(out: Index) {
  for (let [name, rows] of new Map<string, Row[]>()) {
    name = name.slice(1);
    out.set(name, [...(out.get(name) ?? []), ...rows]);
  }
}
