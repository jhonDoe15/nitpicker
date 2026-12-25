import Handlebars from 'handlebars';
let page: HandlebarsTemplateDelegate | undefined;
export function render(data: object) {
  page ??= Handlebars.compile('<p>{{name}}</p>');
  return page(data);
}
