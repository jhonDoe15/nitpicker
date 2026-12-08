package p;

class F6GenericScope {
  <T> Gen<T, T> f(T t) {
    return Gen.<T, T>builder().put(t, t).put(t, t).put(t, t).put(t, t).put(t, t).put(t, t).build();
  }
}
