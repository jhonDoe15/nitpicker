const express = require('express');
const cors = require('cors');
const app = express();
app.post('/hook', (req, res) => res.json(req.body));
app.use(/^\/api/, express.json());
