import express from 'express';
function mount(app: express.Express, api: express.Request) {
  app.get('/orders', h);
  app.get('/users', requireAuth, h);
  api.get('/orders', h);
}
