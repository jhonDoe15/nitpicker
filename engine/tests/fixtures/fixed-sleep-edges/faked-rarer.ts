import { clock } from './clock';

make().install();
mock.timers.enable({ apis: ['Date', kind] });
const fake = vi.useFakeTimers;

it('keeps its unawaited forms', async () => {
  fake();
  await Promise.all([clock.sleep(10)]);
});
