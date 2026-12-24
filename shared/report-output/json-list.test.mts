import { closeSync, openSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker } from '../../core/test-support/temporary-roots.mts';
import { writeJsonList } from './json-list.mts';

const temporaryRoot = temporaryRootMaker('json-list-');

describe('a JSON list written entry by entry', () => {
  it.each([[[]], [['a', { b: 1 }]]])('reads back as %o', (entries) => {
    const file = path.join(temporaryRoot(), 'list.json');
    const descriptor = openSync(file, 'w');

    writeJsonList(descriptor, entries);
    closeSync(descriptor);

    expect(JSON.parse(readFileSync(file, 'utf8'))).toEqual(entries);
  });
});
