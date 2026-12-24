import { describe, expect, it } from 'vitest';
import { parseSourceLines, sourceLines } from './other-languages.mts';

describe('classes compiled from other languages', () => {
  it('names the source file of the outer class of each Groovy and Scala class once', () => {
    const lines = sourceLines([
      { name: 'demo/Rates$', sourceFile: 'Prices.scala' },
      { name: 'demo/Entry', sourceFile: 'Entry.groovy' },
      { name: 'demo/Entry$_run_closure1', sourceFile: 'Entry.groovy' },
      { name: 'demo/Orders', sourceFile: 'Orders.java' },
      { name: 'demo/Lines', sourceFile: 'Lines.kt' },
      { name: 'demo/Stripped', sourceFile: undefined },
    ]);

    expect(lines).toEqual(['demo.Entry -> Entry.groovy', 'demo.Rates -> Prices.scala']);
    expect(parseSourceLines(`${lines.join('\r\n')}\n`)).toEqual([
      { className: 'demo.Entry', sourceFile: 'Entry.groovy' },
      { className: 'demo.Rates', sourceFile: 'Prices.scala' },
    ]);
  });
});
