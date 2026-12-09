import DataLoader from 'dataloader';
new DataLoader(async (keys) => db.query('select * from t where id = any($1)', [keys]));