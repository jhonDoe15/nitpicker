import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { analyzeRustSnapshot } from '../../rust-runner.mts';
import { compilerMessage, metadataJson } from '../../test-support/cargo-messages.mts';
import { engine } from '../test-support/engine-report.mts';
import type { Spawn } from '../../rust-types.mts';
import { MANIFEST } from './test-support/marked-lines.mts';

const tree = scratchTrees('nitpicker-certain-results-');
const SOURCE = `use regex::Regex;

pub fn made(text: &str) -> (Regex, Regex) {
    (Regex::new("a").unwrap(), Regex::new(text).unwrap())
}
`;

function unwrapAt(column: number): string {
  return compilerMessage({
    level: 'warning',
    code: 'clippy::unwrap_used',
    text: 'used `unwrap()` on a `Result` value',
    spans: [{ file: 'src/lib.rs', line: 4, column }],
  });
}

describe.skipIf(engine === undefined)('a whole run', () => {
  it('leaves out what clippy says of a marked result, and shows no mark', () => {
    const root = tree({ 'Cargo.toml': MANIFEST, 'src/lib.rs': SOURCE });
    const outputs = new Map([
      ['metadata', metadataJson(root)],
      ['clippy', [6, 32].map(unwrapAt).join('\n')],
    ]);
    const spawn: Spawn = (_program, [command = '']) => ({
      stdout: outputs.get(command) ?? '',
      stderr: '',
      status: 0,
    });
    const { findings } = analyzeRustSnapshot({
      projectRoot: root,
      spawn,
      environment: { XDG_CACHE_HOME: path.join(root, '.cache'), NITPICKER_ENGINE: engine ?? '' },
    });

    expect(findings.map(({ rule, location }) => [rule, location?.column])).toEqual([
      ['unwrap_used', 32],
    ]);
  });
});
