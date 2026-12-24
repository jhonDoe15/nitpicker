import { GenericContainer, Network } from 'testcontainers';
import { FakeContainer } from './fakes';

const version = 7;

export const tagged = new GenericContainer('postgres:17.2');
export const digest = new GenericContainer('redis@sha256:00');
export const local = new GenericContainer('localhost/app');
export const registry = new GenericContainer('registry:5000/app:1.2');
export const built = new GenericContainer(`redis:${version}`);
export function reassigned() {
  let image = 'redis';
  image = 'redis:7';
  return new GenericContainer(image);
}
export const configured = new GenericContainer(process.env.IMAGE ?? 'redis');
export const fake = new FakeContainer('redis');
export const network = new Network('redis');

export const image_id = new GenericContainer('cafe0123beef');
export async function own() {
  await GenericContainer.fromDockerfile('.').build('app:latest');
  return new GenericContainer('app:latest');
}
