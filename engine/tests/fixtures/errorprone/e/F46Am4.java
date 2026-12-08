package e;
import static org.junit.Assert.assertThrows;
import java.util.*;

public class F46Am4<T> {
  interface Box<X> { X get(); X[] arr(); }
  Box<T> box;
  Box<T[]> abox;
  void a() {
    assertThrows(RuntimeException.class, () -> box.get().toString());
  }
  void b() {
    assertThrows(RuntimeException.class, () -> box.arr().clone());
  }
  void c() {
    assertThrows(RuntimeException.class, () -> abox.get().clone());
  }
}
class F46Am4D {
  interface Box<X> { X get(); X[] arr(); }
  <T> void a(Box<T> box) {
    assertThrows(RuntimeException.class, () -> box.get().toString());
  }
  <T> void b(Box<T> box) {
    assertThrows(RuntimeException.class, () -> box.arr().clone());
  }
  <T> void c(Box<T[]> abox) {
    assertThrows(RuntimeException.class, () -> abox.get().clone());
  }
}
