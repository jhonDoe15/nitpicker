import Handlebars from 'handlebars';
const PAGE = '<p>{{name}}</p>';
export const render = (data: object) => Handlebars.compile(PAGE)(data);
