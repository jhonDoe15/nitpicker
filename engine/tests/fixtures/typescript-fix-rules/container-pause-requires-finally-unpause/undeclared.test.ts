const container = { pause: async () => undefined, unpause: async () => undefined };

it('pauses then resumes', async () => {
  await container.pause();
  await probe();
  await container.unpause();
});
