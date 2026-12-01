it('guards', async () => {
  try {
    await container.pause();
  } finally {
    await container.unpause();
  }
});
