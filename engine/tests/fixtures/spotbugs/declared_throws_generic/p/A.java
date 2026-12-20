package p;
import java.util.function.Supplier;
public class A<Y extends Exception> {
  <X extends Exception> void gen() throws X {}
  <X extends Throwable> void gen2(Supplier<X> s) throws X { throw s.get(); }
  void gen3() throws Y {}
  <X extends Exception> void gen4() throws X, Exception {}
  void c1() throws Exception { gen(); }
  void c2() throws Exception { this.<Exception>gen(); }
  void c3() throws Throwable { gen2(() -> new Throwable()); }
  void c4() throws Exception { gen3(); }
  void c5() throws Exception { new A<Exception>().gen3(); }
}
