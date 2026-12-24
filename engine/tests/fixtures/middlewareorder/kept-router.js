const express = require('express');
const app = express();

const router = express.Router();
router.post('/x', (req, res) => res.json(req.body));
router.use(express.json());
app.use(express.json());
app.use('/r', router);
