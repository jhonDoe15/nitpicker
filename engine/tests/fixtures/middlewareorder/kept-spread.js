const express = require('express');
const cors = require('cors');
const app = express();
app.post('/x', ...stack, (req, res) => res.json(req.body));
app.use(express.json());
