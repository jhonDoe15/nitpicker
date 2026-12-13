import { setTimeout as pause } from 'node:timers/promises';

it('does not save twice', async () => {
  await userEvent.click(button);
  await new Promise((resolve) => setTimeout(resolve, 0));
  await new Promise((resolve) => setTimeout(resolve));
  await sleep();
  await delay(0);
  await pause(0);
  expect(onSave).not.toHaveBeenCalled();
});

it('still waits for wall-clock time', async () => {
  await new Promise((resolve) => setTimeout(resolve, 250));
  await sleep(100);
  await pause(50);
});
