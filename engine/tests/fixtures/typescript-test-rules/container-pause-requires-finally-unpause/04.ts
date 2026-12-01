it('pauses in a try without finally', async () => {
  try {
    await db.pause();
  } catch {
    throw new Error('x');
  }
});
