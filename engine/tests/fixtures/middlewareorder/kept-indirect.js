const express = require('express');
const app = express();

function parser() {
  return express.json();
}
const parse = parser();
app.use(parse);
app.post('/x', (req, res) => res.json(req.body));
app.use(express.json());
