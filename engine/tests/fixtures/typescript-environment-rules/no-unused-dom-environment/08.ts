import { load } from '#app/load';

it('loads', async () => {
  expect(await load()).toBe(1);
});
