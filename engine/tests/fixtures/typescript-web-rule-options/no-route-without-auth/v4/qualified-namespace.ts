import * as hono from 'hono';
function mount(app: hono.Hono) {
  app.get('/orders', h);
}
