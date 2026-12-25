import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { fieldOf, listOf, textOf } from '../../../../../shared/values/readers.mts';

const SCRIPT = path.join(import.meta.dirname, '../../nitpicker_rules.py');
const HEAD = [
  'import asyncio',
  'import httpx',
  'import regions',
  'from regions import CACHE, EMPTY, FEW, FOUND, GROWN, MANY, NAMED, REGIONS, TABLE',
  '',
].join('\n');
const REGIONS = [
  'REGIONS = ["eu", "us"]',
  'FEW = 4 * 4',
  'MANY = 100 * 100',
  'FOUND = load()',
  'GROWN = ["eu"]',
  'GROWN.append(load())',
  'EMPTY = []',
  'TABLE = {"eu": 1}',
  'TABLE[load()] = 2',
  'CACHE = ["eu"]',
  '',
  'def fill():',
  '    global CACHE',
  '    CACHE = load()',
  '',
  'urls = ["eu"]',
  'NAMED = {"eu": 1}',
].join('\n');

function gather(before: string, list = 'urls', parameters = 'urls'): string {
  return [
    `async def load_all(client: httpx.AsyncClient, ${parameters}):`,
    ...(before === '' ? [] : [before.replaceAll(/^/gmu, '    ')]),
    `    return await asyncio.gather(*(client.get(url) for url in ${list}))`,
  ].join('\n');
}

const stop = (test: string): string => `if ${test}:\n    raise ValueError()`;

const SILENT = [
  gather('', 'pair', 'pair: tuple[str, str]'),
  gather('', 'pair', 'pair: "tuple[str, str]"'),
  gather('', 'REGIONS'),
  gather('', 'regions.REGIONS'),
  gather('', 'sorted(REGIONS)'),
  gather(stop('len(urls) > 16')),
  gather(stop('not urls or len(urls) >= 101')),
  gather('if 100 < len(urls):\n    return []'),
  gather(stop('len(urls) > MOST'), 'urls', 'urls, MOST'),
  gather(stop('len(urls) > FEW')),
  gather(stop('len(urls) > 16'), 'list(urls)'),
  gather(stop('len(urls) > 16'), 'range(len(urls))'),
  gather('urls = load()\n' + stop('len(urls) > 16')),
  gather(stop('len(self.urls) > 16'), 'self.urls', 'self'),
  gather('', 'NAMED'),
];

const afterCheck = (change: string, list = 'urls'): string =>
  gather(`${stop(`len(${list}) > 16`)}\n${change}`, list, 'urls, self, more');

const inLoop = (change: string): string =>
  [
    'async def load_all(client: httpx.AsyncClient, urls):',
    '    if len(urls) > 16:',
    '        return []',
    '    while urls:',
    '        await asyncio.gather(*(client.get(url) for url in urls))',
    `        ${change}`,
  ].join('\n');

const REPORTED = [
  afterCheck('self.urls = load()', 'self.urls'),
  afterCheck('self.urls.extend(more)', 'self.urls'),
  afterCheck('self = load()', 'self.urls'),
  afterCheck('urls[len(urls):] = more'),
  afterCheck('urls.setdefault(more, 1)'),
  afterCheck('urls.appendleft(more)'),
  afterCheck('list(map(urls.append, more))'),
  gather(`${stop('len(urls) > 16')}\nelse:\n    urls.extend(more)`, 'urls', 'urls, more'),
  inLoop('urls = load()'),
  inLoop('urls.extend(load())'),
  gather('', 'CACHE'),
  gather('', 'TABLE'),
  gather('', 'EMPTY'),
  gather('', 'REGIONS', 'REGIONS'),
  gather('REGIONS = load()', 'REGIONS'),
  gather('REGIONS.extend(load())', 'REGIONS'),
  gather('', 'NAMED.urls'),
  gather('', 'settings.urls', 'settings'),
  gather(stop('len(urls) > 10**6')),
  gather(stop('len(urls) > 1 << 20')),
  gather(stop('len(urls) > sys.maxsize')),
  gather('MOST = 10 ** 6\n' + stop('len(urls) > MOST')),
  [
    'class Loader:',
    '    MAX = 5000',
    '',
    '    async def load_all(self, client: httpx.AsyncClient, urls):',
    '        if len(urls) > self.MAX:',
    '            raise ValueError()',
    '        return await asyncio.gather(*(client.get(url) for url in urls))',
  ].join('\n'),
  gather('', 'pair', 'pair: tuple[str, ...]'),
  gather('', 'pair', 'pair: list[str]'),
  gather('pair = load()', 'pair', 'pair: tuple[str, str]'),
  gather('', 'FOUND'),
  gather('', 'GROWN'),
  gather('if len(urls) > 16:\n    log(urls)'),
  gather('if len(urls) > 16:\n    log(urls)\nelse:\n    return []'),
  gather(stop('len(urls) == 0')),
  gather(stop('len(urls) > 1')),
  gather(stop('len(urls) < 16')),
  gather(stop('len(urls) > 101')),
  gather(stop('len(urls) > MANY')),
  gather('most = 500\n' + stop('len(urls) > most')),
  gather(stop('len(urls) > len(others)'), 'urls', 'urls, others'),
  gather(stop('len(urls) > 16 and strict'), 'urls', 'urls, strict'),
  gather(stop('len(others) > 16'), 'urls', 'urls, others'),
  gather(stop('len(urls) > 16') + '\nurls = load()'),
  gather(stop('len(urls) > 16') + '\nurls.extend(load())'),
  [
    'async def load_all(client: httpx.AsyncClient, urls, groups):',
    '    if len(urls) > 16:',
    '        return []',
    '    for urls in groups:',
    '        await asyncio.gather(*(client.get(url) for url in urls))',
  ].join('\n'),
];

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-short-lists-'));

function linesByFile(cases: readonly string[]): number[] {
  writeFileSync(path.join(root, 'regions.py'), REGIONS);
  const files = cases.map((code, index) => {
    const file = `case_${String(index)}.py`;
    writeFileSync(path.join(root, file), `${HEAD}\n${code}\n`);
    return file;
  });
  const list = path.join(root, 'files.txt');
  writeFileSync(list, [...files, 'regions.py'].join('\n'));
  const out = path.join(root, 'report.json');
  execFileSync('python3', [SCRIPT, list, out], { cwd: root, timeout: 60_000 });
  const report: unknown = JSON.parse(readFileSync(out, 'utf8'));
  const found = listOf(report)
    .filter((item) => fieldOf(item, 'rule') === 'unbounded-fan-out')
    .map((item) => path.basename(textOf(fieldOf(item, 'path'))));
  return files.map((file) => found.filter((name) => name === path.basename(file)).length);
}

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('unbounded-fan-out short lists', () => {
  it('leaves lists alone that are short', () => {
    expect(linesByFile(SILENT)).toStrictEqual(SILENT.map(() => 0));
  });

  it('reports lists that can be long', () => {
    expect(linesByFile(REPORTED)).toStrictEqual(REPORTED.map(() => 1));
  });
});
