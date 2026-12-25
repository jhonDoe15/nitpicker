import { beforeAll, describe, expect, it } from 'vitest';
import { javaParser, kotlinParser, type JvmParser } from '../test-support/parse-jvm.mts';
import { present } from '../tree/nodes.mts';
import { reportedSymbols } from '../tree/test-support/reported-symbols.mts';

let java: JvmParser | undefined;
let kotlin: JvmParser | undefined;

beforeAll(async () => {
  java = await javaParser();
  kotlin = await kotlinParser();
});

function reported(...methods: readonly string[]): (string | undefined)[] {
  return reportedSymbols(present(java), {
    'src/shop/Shelf.java': `package shop;\nfinal class Shelf {\n${methods.join('\n')}\n}\n`,
  });
}

function store(type: string, { name = 'store', use = 'client.put(key, item)' } = {}): string {
  return `  Receipt ${name}(String key, ${type} item, Clock clock) {
    ledger.open(key, clock.now());
    checkOpen(key);
    try {
      return ledger.close(${use}, clock.now());
    } catch (ShelfException failure) {
      handle(failure);
      throw failure;
    }
  }`;
}

describe('overloads that only pass on the parameter whose type differs', () => {
  it.each([
    ['an array and a text', 'char[]', 'String'],
    ['a number and a text', 'int', 'String'],
    ['two classes', 'Path', 'File'],
  ])('are left alone for %s', (_name, left, right) => {
    expect(reported(store(left), store(right))).toEqual([]);
  });

  it('stay reported when they are constructors, because one can call the other', () => {
    const shelf = (type: string) => `  Shelf(${type} plan, Clock clock, int size) {
      super(plan, clock.zone());
      checkSize(size, limits.of(clock));
      register(this, names.next());
      this.size = size;
    }`;

    expect(reported(shelf('Path'), shelf('File'))).toHaveLength(1);
  });

  it('are left alone in Kotlin', () => {
    const write = (type: string) => `  fun write(item: ${type}, offset: Int, count: Int): Shelf {
      check(!closed) { "closed" }
      ledger.open(offset, clock.now())
      buffer.write(item, offset, count)
      return emit(clock.now(), count)
    }`;
    const text = `package shop\nclass Shelf {\n${write('ByteArray')}\n${write('Text')}\n}\n`;

    expect(reportedSymbols(present(kotlin), { 'src/shop/Shelf.kt': text })).toEqual([]);
  });

  it.each([
    ['a method is called on it', 'client.put(key, item.name())'],
    ['its element is read', 'client.put(key, item[0])'],
    ['it is compared', 'client.put(key, item == null)'],
    ['it is not used', 'client.put(key, key)'],
  ])('stay reported when %s', (_name, use) => {
    expect(reported(store('Path', { use }), store('File', { use }))).toHaveLength(1);
  });

  it('stay reported when one type is the box of the other', () => {
    expect(reported(store('int'), store('Integer'))).toHaveLength(1);
  });

  it('stay reported when one of them takes any object', () => {
    expect(reported(store('Object'), store('File'))).toHaveLength(1);
  });

  it('stay reported when a value differs too', () => {
    const other = store('File').replace('checkOpen(key)', 'checkOpen("all")');

    expect(reported(store('Path'), other)).toHaveLength(1);
  });

  it('stay reported when the methods have two names', () => {
    expect(reported(store('Path'), store('File', { name: 'keep' }))).toHaveLength(1);
  });

  it('stay reported when they hold logic of their own', () => {
    const find = (type: string) => `  Receipt find(${type} item, Clock clock) {
      for (Shelf shelf : shelves.open(clock.now())) {
        Receipt found = shelf.find(item, clock);
        if (found != null) {
          return found;
        }
      }
      return null;
    }`;

    expect(reported(find('Path'), find('File'))).toHaveLength(1);
  });
});
