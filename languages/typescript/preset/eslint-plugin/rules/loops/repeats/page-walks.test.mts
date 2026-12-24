import { cases, typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule as ioInLoop } from '../no-io-in-loop.mts';

typescriptRuleTester().run('no-io-in-loop page walks of a for statement', ioInLoop, {
  valid: cases([
    'for (let page = first; page; page = await client.get(page.next)) { use(page); }',
    'for (let page = first; page; page = await client.get(page.next)) { await repository.saveAll(page.items); }',
    'for (let page = first; ; page = await client.get(page.next)) { if (!page.next) break; }',
    'let page; for (let cursor = first; cursor; cursor = page.next) { page = await api.list({ cursor }); }',
    'let page, next; for (let cursor = first; cursor; cursor = next) { page = await api.list({ cursor }); next = page.next; }',
    'let page, next; for (let c = first; c; c = next) { try { page = await api.list({ c }); } catch { break; } next = page.next; }',
    'let n; for (let c = first; c; c = n) { const { next } = await api.list({ c }); n = next; }',
    'for (let c = first; ; c = c?.trim()) { const res = await api.list({ c }); c = res.next; if (!c) break; }',
  ]),
  invalid: [
    ...[
      'for (let node = first; node; node = node.next) { await repository.save(node.id); }',
      'for (let node = first; node; node = parentOf(node)) { await repository.save(node.id); }',
      'let next; for (let node = first; node; node = next) { next = node.next; await repository.save(node.id); }',
      'let last; for (let i = 0; i < ids.length; i = i + 1) { last = await repository.findById(ids[i]); }',
      'for (let i = 0; i < ids.length; i++, await repository.save(ids[i])) { use(i); }',
      'let row, copy; for (let node = first; node; node = node.next) { [row] = await repository.findById(node.id); copy = row; }',
      'for (let n = first; n; n = n.next, await tick()) { await repository.save(first.id); }',
      'for (let n = first; n; n = parentOf(n)) { found[n.id] = await repository.findById(n.id); }',
    ].map((code) => ({ code, errors: [{ messageId: 'query' }] })),
  ],
});
