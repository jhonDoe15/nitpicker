import DataLoader from 'dataloader';
new DataLoader(async (keys) => keys.map((key) => key.toString()));