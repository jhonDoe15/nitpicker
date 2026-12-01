it('has an argument or brackets', async () => {
  await queue.pause(5);
  await queue['pause']();
  pause();
});
