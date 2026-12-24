let outerId: string;
let eachId: string;
beforeAll(async () => {
  outerId = await seed();
});
beforeEach(async () => {
  eachId = await seed();
});

describe('nested', () => {
  let ownId: string;
  beforeAll(async () => {
    ownId = await seed();
  });
  afterAll(async () => {
    await db.a.deleteMany({ where: { outerId } });
    await db.a.deleteMany({ where: { eachId } });
    await db.a.deleteMany({ where: { ownId } });
  });
});

afterAll(async () => {
  await db.a.deleteMany({ where: { id: outerId } });
});
