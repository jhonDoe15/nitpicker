const CHECK_FLAG = '--check';
export const DATA_FLAG = '--data';

export function requireTypeStripping(stripsTypes) {
  if (!stripsTypes) {
    throw new Error(
      'Building the lint policy rule data needs Node.js 22.18 or newer, which strips types',
    );
  }
}

function finishOf(options, steps) {
  if (options.includes(CHECK_FLAG)) {
    return steps.reportStale;
  }
  return options.includes(DATA_FLAG) ? steps.writeData : steps.writeAll;
}

export async function generate(options, steps) {
  const writes = !(options.includes(CHECK_FLAG) || options.includes(DATA_FLAG));
  const generated = await steps.registry();
  const ruleMeta = options.includes(DATA_FLAG) ? [] : await steps.ruleMeta();
  const registry = new Map([...generated, ...ruleMeta]);
  if (writes) {
    steps.writeRegistry(registry);
  }
  const reference = await steps.reference();
  await steps.refresh(reference);
  return finishOf(options, steps)({ registry, reference });
}
