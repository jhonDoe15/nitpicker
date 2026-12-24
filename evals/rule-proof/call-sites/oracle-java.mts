import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';

type Call = { readonly file: string; readonly line: number };
type Fact = {
  readonly file: string;
  readonly line: number;
  readonly name: string;
  readonly params: readonly unknown[];
  readonly incomplete: string | null;
  readonly calls: readonly Call[];
};
type Invoke = { owner: string; method: string; descriptor: string; line: number };
type Method = { key: string; name: string; firstLine: number; bridge: boolean; invokes: Invoke[] };
type Class = {
  name: string;
  superclass: string;
  interfaces: string[];
  source: string;
  methods: Method[];
  handles: Invoke[];
};

const joined = 'judged with the method it implements';
const open = (fact: Fact | undefined): Fact | undefined =>
  fact?.incomplete === null || fact?.incomplete === joined ? fact : undefined;

const [classes = '.', factsFile = ''] = process.argv.slice(2);
const facts = (JSON.parse(readFileSync(factsFile, 'utf8')) as { functions: Fact[] }).functions;

function parse(text: string): Class {
  const own = /this_class: #\d+\s+\/\/ "?([^\s"]+)/u.exec(text)?.[1] ?? '';
  const superclass = /super_class: #\d+\s+\/\/ "?([^\s"]+)/u.exec(text)?.[1] ?? '';
  const source = /SourceFile: "([^"]+)"/u.exec(text)?.[1] ?? '';
  const header =
    /^(?:(?:public|final|abstract) )*(?:class|interface) .*$/mu
      .exec(text)?.[0]
      .replaceAll(/<(?:[^<>]|<(?:[^<>]|<[^<>]*>)*>)*>/gu, '') ?? '';
  const clause =
    header.startsWith('interface') || header.includes(' interface ') ? 'extends' : 'implements';
  const named = new RegExp(` ${clause} (.+)$`, 'u').exec(header)?.[1]?.split(',') ?? [];
  const interfaces = named.map((name) => name.trim().replaceAll('.', '/'));
  const found: Class = { name: own, superclass, interfaces, source, methods: [], handles: [] };
  let method: Method | undefined;
  let signature = '';
  let pending: (Invoke & { offset: number })[] = [];
  let lines: [number, number][] = [];
  const close = (): void => {
    if (method === undefined) {
      return;
    }
    lines.sort((a, b) => a[1] - b[1]);
    method.firstLine = Math.min(...lines.map(([line]) => line));
    for (const { offset, ...invoke } of pending) {
      const at = lines.findLast(([, start]) => start <= offset);
      method.invokes.push({ ...invoke, line: at?.[0] ?? 0 });
    }
    [pending, lines] = [[], []];
  };
  for (const row of text.split('\n')) {
    const handle = /REF_(?:invoke\w+|newInvokeSpecial) (?:([^.\s]+)\.)?"?([^:"]+)"?:(\S+)/u.exec(
      row,
    );
    if (handle !== null && !row.includes('= MethodHandle')) {
      const [, owner = own, name = '', descriptor = ''] = handle;
      found.handles.push({ owner: owner.replaceAll('"', ''), method: name, descriptor, line: 0 });
    }
    const descriptor = /^ {4}descriptor: (\(\S+)/u.exec(row);
    if (descriptor !== null) {
      close();
      const name = signature.replace(/\(.*$/u, '').split(' ').at(-1) ?? '';
      method = {
        key: `${name}${descriptor[1] ?? ''}`,
        name,
        firstLine: 0,
        bridge: false,
        invokes: [],
      };
      found.methods.push(method);
    }
    if (method !== undefined && row.includes('ACC_BRIDGE')) {
      method.bridge = true;
    }
    if (/^ {2}\S.*\(.*;$/u.test(row)) {
      signature = row;
    }
    const call =
      /^\s+(\d+): invoke(?!dynamic)\w+\s.*\/\/ (?:Interface)?Method (?:([^.\s]+)\.)?"?([^:"]+)"?:(\S+)/u.exec(
        row,
      );
    if (call !== null) {
      const [, offset = '0', owner = own, name = '', taken = ''] = call;
      pending.push({
        offset: Number(offset),
        owner: owner.replaceAll('"', ''),
        method: name,
        descriptor: taken,
        line: 0,
      });
    }
    const line = /^\s+line (\d+): (\d+)$/u.exec(row);
    if (line !== null) {
      lines.push([Number(line[1]), Number(line[2])]);
    }
  }
  close();
  return found;
}

const compiled = readdirSync(classes, { recursive: true, encoding: 'utf8' })
  .filter((file) => file.endsWith('.class'))
  .map((file) => path.join(classes, file));
const all = new Map<string, Class>();
for (let at = 0; at < compiled.length; at += 50) {
  const output = execFileSync('javap', ['-c', '-p', '-v', ...compiled.slice(at, at + 50)], {
    encoding: 'utf8',
    maxBuffer: 1 << 30,
    env: { ...process.env, JAVA_TOOL_OPTIONS: '' },
  });
  for (const text of output.split(/^Classfile /mu).slice(1)) {
    const found = parse(text);
    all.set(found.name, found);
  }
}

const sourceOf = (found: Class): string =>
  path.posix.join(path.posix.dirname(found.name), found.source);
const complete = facts.filter((fact) => fact.incomplete === null);
const byName = Map.groupBy(facts, (fact) => fact.name.slice(fact.name.lastIndexOf('.') + 1));

function factOf(owner: string, key: string): Fact | undefined {
  const found = all.get(owner);
  if (found === undefined) {
    return undefined;
  }
  const method = found.methods.find((it) => it.key === key);
  const inherited = (): Fact | undefined =>
    [found.superclass, ...found.interfaces]
      .map((name) => factOf(name, key))
      .find((fact) => fact !== undefined);
  if (method === undefined) {
    return inherited();
  }
  const short = found.name.slice(found.name.lastIndexOf('/') + 1).replaceAll('$', '.');
  const same = (byName.get(method.name) ?? []).filter(
    (fact) => fact.file.endsWith(sourceOf(found)) && fact.name === `${short}.${method.name}`,
  );
  const taken =
    (/^[^(]*\((.*)\)/u.exec(key)?.[1] ?? '').match(/\[*(?:L[^;]+;|[BCDFIJSZ])/gu)?.length ?? 0;
  const fitting = same.filter((fact) => fact.params.length === taken);
  if (fitting.length === 0 && !key.startsWith('<')) {
    return inherited();
  }
  if (method.firstLine === Number.POSITIVE_INFINITY) {
    return fitting.length === 1 ? open(fitting[0]) : undefined;
  }
  const before = fitting.filter((fact) => fact.line <= method.firstLine);
  const nearest = before.toSorted((a, b) => b.line - a.line)[0];
  return open(nearest);
}

const shape = (fact: Fact): string =>
  `${fact.name.slice(fact.name.lastIndexOf('.') + 1)}/${String(fact.params.length)}`;
const listed = facts.filter((fact) => [null, 'only tests call it'].includes(fact.incomplete));
const heads = Map.groupBy(listed, shape);

function holder(fact: Fact, place: string): Fact {
  if (fact.incomplete !== joined) {
    return fact;
  }
  const listing = heads
    .get(shape(fact))
    ?.find((head) =>
      head.calls.some((call) => `${call.file}:${String(call.line)}`.endsWith(place)),
    );
  return listing ?? fact;
}

const seen = new Map<Fact, Map<string, number>>();
const places = (file: string, line: number): string => `${file}:${String(line)}`;
const missed: string[] = [];
const fewer = new Set<string>();
let references = 0;
for (const found of all.values()) {
  for (const method of found.methods.filter((it) => !it.bridge)) {
    for (const invoke of method.invokes) {
      const target = factOf(invoke.owner, `${invoke.method}${invoke.descriptor}`);
      if (target === undefined) {
        continue;
      }
      references += 1;
      const place = places(sourceOf(found), invoke.line);
      const fact = holder(target, place);
      const counts = seen.get(fact) ?? new Map<string, number>();
      seen.set(fact, counts);
      const count = (counts.get(place) ?? 0) + 1;
      counts.set(place, count);
      const listed = fact.calls.filter((call) =>
        places(call.file, call.line).endsWith(place),
      ).length;
      if (listed === 0) {
        missed.push(`${fact.name} (${fact.file}:${String(fact.line)}) from ${place}`);
      } else if (listed < count) {
        fewer.add(`${fact.name} from ${place}`);
      }
    }
  }
  for (const handle of found.handles.filter((it) => !it.method.startsWith('lambda$'))) {
    const fact = factOf(handle.owner, `${handle.method}${handle.descriptor}`);
    if (fact !== undefined) {
      missed.push(
        `${fact.name} (${fact.file}:${String(fact.line)}) held as a method handle in ${found.name}`,
      );
    }
  }
}
const unconfirmed = complete.flatMap((fact) =>
  fact.calls
    .filter(
      (call) =>
        ![...(seen.get(fact)?.keys() ?? [])].some((place) =>
          places(call.file, call.line).endsWith(place),
        ),
    )
    .map((call) => `${fact.name} from ${places(call.file, call.line)}`),
);

console.log(
  JSON.stringify({
    complete: complete.length,
    references,
    missed: missed.length,
    unconfirmed: unconfirmed.length,
    repeatedOnOneLine: fewer.size,
    examples: {
      repeatedOnOneLine: [...fewer].slice(0, 15),
      missed: missed.slice(0, 15),
      unconfirmed: unconfirmed.slice(0, 15),
    },
  }),
);
process.exitCode = missed.length + unconfirmed.length > 0 || references === 0 ? 1 : 0;
