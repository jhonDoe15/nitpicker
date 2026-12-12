import Loader from 'dataloader';
new Loader<string, User>(async (keys: readonly string[]) => { const rows = await db.user.findMany(); return rows; });