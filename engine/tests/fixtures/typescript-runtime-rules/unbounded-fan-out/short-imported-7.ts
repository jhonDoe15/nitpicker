import { spread } from './short-regions';
await Promise.all(spread.map((region) => fetch(region)));
