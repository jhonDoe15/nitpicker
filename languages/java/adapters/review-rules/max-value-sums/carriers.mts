import { textAt } from '../../reuse/source/jvm-members.mts';
import { openerAt, partnerAt } from './source/positions.mts';
import {
  angleStep,
  between,
  forward,
  frameAt,
  splitTopLevel,
  startsNewLine,
} from './source/source-file.mts';
import { accessorName, valueKind } from './values/values.mts';
import type { CarrierState, Frame, KindMap, Mark, NumberKind, SourceFile } from './sum-types.mts';

const ENDS_VALUE = new Set([';', ',', ')', '}', ']']);
const KEYWORDS = new Set([
  'if',
  'for',
  'while',
  'switch',
  'catch',
  'synchronized',
  'return',
  'when',
  'fun',
  'super',
  'this',
]);
const ROUNDS = 8;
const TYPE_ENDS = new Set([',', ')', ';', '{', '}']);
const PAGE_FACTORIES = new Map([
  ['of', 1],
  ['ofSize', 0],
]);
const PAGE_TYPES = new Set(['PageRequest', 'Pageable']);

function store(): CarrierState {
  const state: CarrierState = {
    frames: new Map(),
    files: new Map(),
    fields: new Map(),
    topLevel: new Map(),
    marks: [],
    size: 0,
    remember: (map, key, kind) => {
      if (!map.has(key)) {
        map.set(key, kind);
        state.size += 1;
      }
    },
  };
  return state;
}

function nested<Key>(map: Map<Key, KindMap>, key: Key): KindMap {
  const found = map.get(key) ?? new Map<string, NumberKind>();
  map.set(key, found);
  return found;
}

function valueEnd(source: SourceFile, from: number): number {
  let last = from;
  for (const { index, end, group } of forward(source, from)) {
    const stops =
      ENDS_VALUE.has(textAt(source.tokens, index)) ||
      (index > from && startsNewLine(source.tokens, index));
    if (!group && stops) {
      return index;
    }
    last = end;
  }
  return last;
}

function typeEnd(source: SourceFile, from: number): number | undefined {
  const { tokens } = source;
  let angle = 0;
  for (const { index, group } of forward(source, from)) {
    const text = textAt(tokens, index);
    if (startsNewLine(tokens, index)) {
      return undefined;
    }
    angle += angleStep(text);
    if (text === '=') {
      return index + 1;
    }
    if ((!group || text === '{') && angle <= 0 && TYPE_ENDS.has(text)) {
      return undefined;
    }
  }
  return undefined;
}

function assignmentStart(source: SourceFile, index: number): number | undefined {
  const { tokens } = source;
  if (tokens[index]?.kind !== 'identifier' || textAt(tokens, index - 1) === ':') {
    return undefined;
  }
  const next = textAt(tokens, index + 1);
  if (next === '=') {
    return index + 2;
  }
  return source.kotlin && next === ':' ? typeEnd(source, index + 2) : undefined;
}

function recordNamed(
  state: CarrierState,
  source: SourceFile,
  { index, kind }: { index: number; kind: NumberKind },
): void {
  const { tokens } = source;
  const open = openerAt(source, index);
  const declared = source.frames.find((each) => each.open === open);
  if (declared === undefined) {
    state.marks.push({ callee: tokens[open - 1]?.text, name: textAt(tokens, index), kind });
  } else {
    state.remember(nested(state.frames, declared), textAt(tokens, index), kind);
  }
}

function recordField(
  state: CarrierState,
  source: SourceFile,
  { index, kind }: { index: number; kind: NumberKind },
): void {
  const name = textAt(source.tokens, index);
  state.remember(nested(state.files, source.file), name, kind);
  state.remember(state.fields, name, kind);
  if (source.opener[index] === -1) {
    state.remember(state.topLevel, name, kind);
  }
}

function isNamedArgument(source: SourceFile, index: number): boolean {
  const { tokens, kotlin } = source;
  const before = textAt(tokens, index - 1);
  return (
    kotlin && (before === '(' || before === ',') && textAt(tokens, openerAt(source, index)) === '('
  );
}

function recordAssignment(state: CarrierState, source: SourceFile, index: number): void {
  const from = assignmentStart(source, index);
  if (from === undefined) {
    return;
  }
  const { tokens } = source;
  const member = textAt(tokens, index - 1) === '.';
  const frame = frameAt(source, index);
  const kind = valueKind(state, { source, frame }, { from, to: valueEnd(source, from) });
  if (kind === undefined || (member && textAt(tokens, index - 2) !== 'this')) {
    return;
  }
  if (isNamedArgument(source, index)) {
    recordNamed(state, source, { index, kind });
  } else if (frame !== undefined && !member) {
    state.remember(nested(state.frames, frame), textAt(tokens, index), kind);
  } else {
    recordField(state, source, { index, kind });
  }
}

function recordCall(state: CarrierState, source: SourceFile, index: number): void {
  const { tokens } = source;
  const callee = tokens[index];
  const closing = partnerAt(source, index + 1);
  if (
    callee?.kind !== 'identifier' ||
    KEYWORDS.has(callee.text) ||
    textAt(tokens, index + 1) !== '(' ||
    closing < 0
  ) {
    return;
  }
  const args = splitTopLevel(source, { from: index + 2, to: closing });
  const frame = frameAt(source, index);
  const kinds = args.map((span) => valueKind(state, { source, frame }, span));
  for (const [position, kind] of kinds.entries()) {
    if (kind !== undefined) {
      state.marks.push({ callee: callee.text, position, count: args.length, kind });
    }
  }
  recordPageSize(state, { source, frame }, { index, kinds });
}

function recordPageSize(
  state: CarrierState,
  { source, frame }: { source: SourceFile; frame: Frame | undefined },
  { index, kinds }: { index: number; kinds: readonly (NumberKind | undefined)[] },
): void {
  const { tokens } = source;
  const factory = PAGE_FACTORIES.get(textAt(tokens, index));
  const owner = tokens[index - 1]?.text === '.' && PAGE_TYPES.has(textAt(tokens, index - 2));
  const kind = factory === undefined ? undefined : kinds[factory];
  if (owner && frame !== undefined && kind !== undefined) {
    state.remember(nested(state.frames, frame), '.pageSize', kind);
  }
}

function recordReturn(state: CarrierState, source: SourceFile, frame: Frame): void {
  const { tokens } = source;
  const first = tokens[frame.body.from]?.text === 'return' ? frame.body.from + 1 : frame.body.from;
  const last = tokens[frame.body.to - 1]?.text === ';' ? frame.body.to - 1 : frame.body.to;
  const single = tokens.slice(first, last).every(({ text }) => text !== ';');
  const kind = single ? valueKind(state, { source, frame }, { from: first, to: last }) : undefined;
  if (kind !== undefined && frame.params.length === 0) {
    state.remember(state.fields, frame.name, kind);
    state.remember(state.fields, accessorName(frame.name), kind);
  }
}

function applyMark(
  state: CarrierState,
  { frame, kotlin }: { frame: Frame; kotlin: boolean },
  mark: Mark,
): void {
  const param =
    'name' in mark
      ? frame.params.find(({ name }) => name === mark.name)
      : frame.params[mark.position];
  const fits =
    'name' in mark ||
    (kotlin ? mark.count <= frame.params.length : mark.count === frame.params.length);
  if (param !== undefined && fits) {
    state.remember(nested(state.frames, frame), param.name, mark.kind);
  }
}

function applyMarks(state: CarrierState, sources: readonly SourceFile[]): void {
  const declared = sources.flatMap(({ kotlin, frames }) =>
    frames.map((frame) => ({ frame, kotlin })),
  );
  const marksByCallee = Map.groupBy(state.marks, ({ callee }) => callee);
  for (const each of declared) {
    for (const mark of marksByCallee.get(each.frame.name) ?? []) {
      applyMark(state, each, mark);
    }
  }
}

function scan(state: CarrierState, source: SourceFile): void {
  for (const frame of source.frames) {
    recordReturn(state, source, frame);
  }
  for (const index of Array.from(source.tokens.keys())) {
    recordAssignment(state, source, index);
    recordCall(state, source, index);
  }
}

function round(state: CarrierState, sources: readonly SourceFile[]): boolean {
  const before = state.size;
  state.marks = [];
  for (const source of sources) {
    scan(state, source);
  }
  applyMarks(state, sources);
  return state.size === before;
}

export function collectCarriers(sources: readonly SourceFile[]): CarrierState {
  const state = store();
  between(0, ROUNDS).some(() => round(state, sources));
  return state;
}
