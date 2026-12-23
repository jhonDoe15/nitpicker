class Calls {
  void call(Object... values) {}

  void run(Object value) {
    call(new Object[] {null});
    call(new Object[] {value});
    call(new Object[] {null, null});
    call(new Object[] {(Object) null});
  }
}
