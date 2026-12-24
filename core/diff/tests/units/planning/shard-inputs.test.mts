import path from 'node:path';
import { writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import {
  readAndValidateShard,
  readJson,
  readUnchangedShards,
} from '../../../sharding/read-shards.mts';
import { parseArguments } from '../../../sharding/arguments.mts';
import {
  analyzer,
  useShardFixtures,
  writeShard,
} from '../../../sharding/test-support/shard-fixtures.mts';

const { createFixture } = useShardFixtures();

function shardRoot(): string {
  const { inputRoot } = createFixture();
  writeShard(inputRoot, 0, { tools: ['lint'] });
  return inputRoot;
}

function rewritten(file: string, text: string): string {
  const root = shardRoot();
  writeFileSync(path.join(root, '0', file), text);
  return root;
}

const read = (root: string) => readAndValidateShard(root, 0, [analyzer('lint')]);

describe('a quality shard that cannot be merged', () => {
  it.each([
    ['summary.json', '{}', 'Quality shard 0 expected analyzers lint but reported '],
    ['new-findings.json', '{}', 'Quality shard 0 newFindings must be an array'],
    [
      'new-findings.json',
      '[{"tool":"other"}]',
      'Quality shard 0 reported unexpected analyzer other',
    ],
    ['tool-errors.json', '{}', 'Quality shard 0 toolErrors must be an array'],
    [
      'tool-errors.json',
      '[{"tool":"other"}]',
      'Quality shard 0 reported unexpected analyzer other',
    ],
  ])('rejects %s holding %s', (file, text, message) => {
    expect(() => read(rewritten(file, text))).toThrow(message);
  });

  it('rejects a shard run under another analyzer version', () => {
    const changed = { ...analyzer('lint'), version: '2' };

    expect(() => readAndValidateShard(shardRoot(), 0, [changed])).toThrow(
      new Error('Quality shard 0 has stale policy for lint'),
    );
  });

  it.each([
    ['summary.json', 'null', 'Quality shard summary must be an object'],
    ['tool-errors.json', '{}', 'Quality shard summary and tool errors must be JSON values'],
  ])('rejects an unchanged %s holding %s', (file, text, message) => {
    const root = shardRoot();
    writeFileSync(path.join(root, '0', 'summary.json'), '{"noChanges":true}');
    writeFileSync(path.join(root, '0', file), text);

    expect(() => readUnchangedShards(root, 1)).toThrow(new TypeError(message));
  });

  it('refuses a file outside the shard folder', () => {
    expect(() => readJson('/shards', '../a.json', 0)).toThrow(
      new Error('Quality shard 0 file ../a.json is outside its folder'),
    );
  });
});

describe('aggregate arguments', () => {
  it('reads the details flag', () => {
    const parsed = parseArguments(['--input-root', 'in', '--shard-count', '2', '--details']);

    expect(parsed).toStrictEqual({
      kind: 'run',
      inputRoot: 'in',
      outputRoot: undefined,
      shardCount: 2,
      policyRoot: undefined,
      details: true,
    });
  });

  it.each([
    [[], '--input-root is required'],
    [['--input-root', 'in'], '--shard-count is required'],
  ])('rejects %j', (commandArguments, message) => {
    expect(() => parseArguments(commandArguments)).toThrow(new Error(message));
  });
});
