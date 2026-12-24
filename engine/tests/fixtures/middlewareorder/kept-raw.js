const express = require('express');
const app = express();

const getRawBody = require('raw-body');
app.post('/x', async (req, res) => {
  req.body = await getRawBody(req);
  res.json(req.body);
});
app.use(express.json());
