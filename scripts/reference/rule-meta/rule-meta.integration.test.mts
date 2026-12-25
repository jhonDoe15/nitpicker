import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { RULE_META_FILE, ruleMetaSource, withoutRoots } from './rule-meta.mts';

const REPOSITORY_ROOT = path.resolve(import.meta.dirname, '../../..');

describe("the lint policy registry's data", () => {
  it('is what the installed plugins and the nitpicker rule modules hold now', async () => {
    const committed = readFileSync(path.join(REPOSITORY_ROOT, RULE_META_FILE), 'utf8');

    expect(committed).toBe(await ruleMetaSource(REPOSITORY_ROOT));
  });

  it('holds no path of the checkout it was generated in', async () => {
    const generated = await ruleMetaSource(REPOSITORY_ROOT);

    expect(generated.includes(REPOSITORY_ROOT)).toBe(false);
  });

  it('leaves out the folder of a linked install too, also when it holds the checkout', () => {
    const text = '"/main/node_modules/a.js" "/main/trees/one/b.js"';

    expect(withoutRoots(text, ['/main', '/main/trees/one'])).toBe('"node_modules/a.js" "b.js"');
  });
});
