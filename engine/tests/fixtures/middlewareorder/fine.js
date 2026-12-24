const express = require('express');
const app = express();
const router = express.Router();
app.use('/hook', express.raw({ type: '*/*' }), (req, res) => res.send(req.body));
app.get('/health', (req, res) => res.json({ ok: true }));
app.use(express.json());
app.post('/users', (req, res) => res.json(req.body));
router.use((req, res, next) => next());
app.use((error, req, res, next) => res.status(500).end());

function build() {
  const other = express();
  other.post('/x', express.json(), (req, res) => res.send(req.body));
  other.use(express.json());
  return other;
}
