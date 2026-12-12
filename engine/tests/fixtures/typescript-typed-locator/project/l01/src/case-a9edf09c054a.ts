import { Container } from 'inversify';
export class Service { constructor(private readonly c: Container) {}
  run() { return this.c.resolve(Service); } }