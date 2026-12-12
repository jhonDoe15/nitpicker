package p;

class Plain {
  Object build(lib.Api api) {
    api.fresh();
    return new lib.Api();
  }
}
