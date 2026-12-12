package p;

class Calls {
  void call(lib.Api api) {
    api.stale();
    api.stale("a" + "b");
    lib.Api.old(2);
    lib.Api.old();
  }
}
