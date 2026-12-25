import Handlebars from 'handlebars';
export const render = (text: string, data: object) => Handlebars.compile(text)(data);
