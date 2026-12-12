import DataLoader from 'dataloader';
new DataLoader(async (keys) => cache.getMany(keys));