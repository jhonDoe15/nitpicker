package shop.stale;

class Mid {}

class Base extends Mid {}

interface Left {}

interface Right {}

interface Top extends Left, Right {}

interface Rows {}

interface Lines extends Rows, Iterable<String> {}
