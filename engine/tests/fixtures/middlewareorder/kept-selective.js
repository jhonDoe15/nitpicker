const express = require('express');
const app = express();

app.use((error, req, res, next) => {
  if (error instanceof SyntaxError) {
    res.status(400).end();
  }
});
app.post('/x', (req, res) => res.json(req.body));
