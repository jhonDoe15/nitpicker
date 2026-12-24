const express = require('express');
const cors = require('cors');
const app = express();
const fileUpload = require('express-fileupload');
app.post('/x', fileUpload(), (req, res) => res.json(req.body));
app.use(express.json());
