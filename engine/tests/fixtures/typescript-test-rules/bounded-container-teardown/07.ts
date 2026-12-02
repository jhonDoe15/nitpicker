let db: string;
afterEach(function () {
  db.stop();
});
afterEach(() => {
  const agent = make();
  agent.stop();
  agent.stop();
});
