const express = require('express');
const app = express();

app.post('/x', (req, res) => res.json(req.body));
it('x', () => {
  const app = express();
  app.use(express.json());
});
