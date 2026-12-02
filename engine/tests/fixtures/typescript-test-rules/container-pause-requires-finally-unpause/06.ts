it('pauses in a callback inside a guarded try', async () => {
  try {
    await run(async () => db.pause());
  } finally {
    await db.unpause();
  }
});
