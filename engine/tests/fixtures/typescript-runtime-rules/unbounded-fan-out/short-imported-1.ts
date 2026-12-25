import * as all from './short-regions';
await Promise.all(all.REGIONS.map((region) => fetch(region)));
