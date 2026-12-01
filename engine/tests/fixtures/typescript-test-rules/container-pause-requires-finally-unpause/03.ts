it('pauses in the finally block', async () => {
  try {
    await work();
  } finally {
    await db.pause();
  }
});
