afterAll(async () => {
  await teardownContainer(container);
  await this.service.containerPool.stop();
  await container['stop']();
});
