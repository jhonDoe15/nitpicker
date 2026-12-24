const express = require('express');
const cors = require('cors');
const app = express();
const { jsonParser } = require('./parsers');
app.post('/x', [jsonParser, (req, res) => res.json(req.body)]);
app.use(express.json());
