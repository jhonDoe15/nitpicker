import * as extra from './shared/extra';
export const x = [new extra.Wrapper('a'), extra.Wrapper.of('a'), new extra.Wrapper('a').method('b'), new extra.Child('a'), new extra.FieldOnly(), new extra.StaticOnly(), new extra.ArrowField().value('a'), new extra.Wrapper];
