import DataLoader from 'dataloader';
function other(keys) { return []; }
new DataLoader(async (keys) => keys.map((key) => key));