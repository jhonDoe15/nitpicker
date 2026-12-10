import { container } from 'tsyringe';
export class Service { private readonly c = container; run(token: string) { return this.c.resolve(token); } static make(token: string) { return new Service().run(token); } }
export const x = [new Service().run('a'), Service.make('b')];
