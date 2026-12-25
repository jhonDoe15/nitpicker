import { describe, expect, it } from 'vitest';
import { engine, limitFindings, measured } from './test-support/measured.mts';

const NEST = 'if value > limit { if value % 2 == 0 { for part in 0..value { keep(part); } } }';

function inLoop(block: string): string {
  return `pub async fn run(limit: u32) -> u32 {\n    loop {\n        ${block}\n    }\n}\n`;
}

function sizeOf(block: string) {
  return measured(inLoop(block));
}

function select(arms: string, name = 'tokio::select!'): string {
  return `${name} { ${arms} }`;
}

describe.skipIf(engine === undefined)('the arms of select!', () => {
  it('count as one level, one path for each arm after the first, and their own statements', () => {
    expect(sizeOf(select(`Some(value) = left() => { ${NEST} } _ = right() => return 1,`))).toEqual([
      { name: 'run', statements: 6, nesting: 5, complexity: 6 },
    ]);
  });

  it.each([
    [
      'blocks, with and without a comma',
      'v = left() => { keep(v); } w = right() => { if w > limit { return w; } }, else => { keep(0); }',
      '1 => { keep(1); } w => { if w > limit { return w; } }, _ => { keep(0); }',
    ],
    [
      'single expressions',
      'v = left() => return v, _ = right() => keep(1), else => break',
      '1 => return 1, 2 => keep(1), _ => break',
    ],
    [
      'an if in place of a block',
      '_ = left() => if limit > 3 { return 1; }, _ = right() => {}',
      '1 => if limit > 3 { return 1; }, _ => {}',
    ],
    [
      'guards',
      '_ = left(), if limit > 1 => return 1, _ = right(), if limit > 2 && limit < 9 => {}',
      '1 if limit > 1 => return 1, _ if limit > 2 && limit < 9 => {}',
    ],
    [
      'a match inside an arm',
      '_ = left() => match limit { 1 => return 1, _ => {} }, _ = right() => {}',
      '1 => match limit { 1 => return 1, _ => {} }, _ => {}',
    ],
    [
      'a macro call inside an arm',
      '_ = left() => { println!("{}", if limit > 2 { 1 } else { 0 }); } _ = right() => {}',
      '1 => { println!("{}", if limit > 2 { 1 } else { 0 }); } _ => {}',
    ],
  ])('count like the arms of a match: %s', (_, selected, matched) => {
    expect(sizeOf(select(selected))).toEqual(sizeOf(`match limit { ${matched} }`));
  });

  it('do not count the word biased as an arm', () => {
    const arms = `_ = left() => { ${NEST.replaceAll('value', 'limit')} } _ = right() => {}`;

    expect(sizeOf(select(`biased; ${arms}`))).toEqual(sizeOf(select(arms)));
    expect(sizeOf(select(arms))).toEqual([
      { name: 'run', statements: 6, nesting: 5, complexity: 6 },
    ]);
  });

  it('count when one select! is inside another', () => {
    const inner = select('_ = left() => { if limit > 1 { return 1; } } _ = right() => {}');

    expect(sizeOf(select(`_ = left() => { ${inner} } _ = right() => {}`))).toEqual([
      { name: 'run', statements: 5, nesting: 4, complexity: 5 },
    ]);
  });

  it.each([
    'select!',
    'tokio::select!',
    'futures::select!',
    'futures::select_biased!',
    'select_biased!',
  ])('count for %s', (name) => {
    const arms = 'value = left() => { if value > limit { return value; } } _ = right() => {}';

    expect(sizeOf(select(arms, name))).toEqual([
      { name: 'run', statements: 4, nesting: 3, complexity: 4 },
    ]);
  });

  it('are held to the limits, at the function that holds them', () => {
    const steps = Array.from({ length: 60 }, (_, step) => `log(${String(step)});`).join('\n');

    expect(limitFindings(inLoop(select(`value = left() => { ${NEST} }`)))).toEqual([
      'function-control-nesting-limit 1',
    ]);
    expect(limitFindings(inLoop(select(`_ = left() => {\n${steps}\n}`)))).toContain(
      'function-statements-limit 1',
    );
  });
});

describe.skipIf(engine === undefined)('what does not change', () => {
  it('has no finding for a loop with many arms that only call functions', () => {
    const block = select(
      'Some(row) = rows.next() => save(row).await, Some(job) = jobs.recv() => start(job), _ = tick.tick() => flush().await, _ = stop.cancelled() => return 0,',
    );

    expect(sizeOf(block)).toEqual([{ name: 'run', statements: 2, nesting: 2, complexity: 5 }]);
    expect(limitFindings(inLoop(block))).toEqual([]);
  });

  it('measures other macros with arms as before, since their arms can mean anything', () => {
    const block = 'route! { left => { if limit > 1 { if limit > 2 { return 1; } } } right => {} }';

    expect(sizeOf(block)).toEqual([{ name: 'run', statements: 2, nesting: 1, complexity: 2 }]);
  });

  it('measures a select! it cannot read as before', () => {
    const block = select('left => if { return 1; } when right');

    expect(sizeOf(block)).toEqual([{ name: 'run', statements: 2, nesting: 1, complexity: 2 }]);
  });

  it('does not take an arrow in a text or a closure for an arm', () => {
    const block = select(
      'value = left("a => if b") => keep(match value { 1 => "=>", _ => "if" }), _ = right() => {}',
    );

    expect(sizeOf(block)).toEqual([{ name: 'run', statements: 2, nesting: 3, complexity: 4 }]);
  });
});
