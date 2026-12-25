import { REGIONS } from './short-regions';
await Promise.all(REGIONS.map((region) => fetch(region)));
