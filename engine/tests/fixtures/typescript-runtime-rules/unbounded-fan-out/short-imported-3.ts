import { Region } from './short-regions';
await Promise.all(Object.values(Region).map((region) => fetch(region)));
