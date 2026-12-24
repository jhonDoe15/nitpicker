const express = require('express');
const app = express();

ready.then(() => {
  app.post('/x', (req, res) => res.json(req.body));
});
app.use(express.json());
