import com.google.errorprone.annotations.Immutable;
import com.google.errorprone.annotations.ImmutableTypeParameter;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Function;

class Inst {
  static class G<@ImmutableTypeParameter T> {
    G() {}
    G(T t) {}
  }

  interface I<@ImmutableTypeParameter T> {}

  static class Mut {}

  @Immutable
  static class Imm {}

  static class A extends G<Mut> {}
  static class B implements I<List<String>> {}
  static class C implements I<String> {}
  static class D<X> extends G<X> {}
  static class R extends G {}

  static <@ImmutableTypeParameter T> T id(T t) { return t; }
  static <@ImmutableTypeParameter T> void two(T a, T b) {}
  static <@ImmutableTypeParameter T> void listed(List<T> a) {}
  static <@ImmutableTypeParameter T> void fn(Function<? super T, ? extends T> f) {}

  void m(Mut mut, Imm imm, List<Mut> muts, String s, ArrayList<Mut> arr) {
    G<Mut> a = new G<>();
    G<Mut> b = new G<Mut>();
    G<String> c = new G<>();
    G raw = new G();
    Object d = new G<Mut>() {};
    G<Mut> e = new G<>() {};
    id(mut);
    id(imm);
    id(s);
    id(3);
    Inst.<Mut>id(null);
    Inst.<Imm>id(null);
    two(mut, mut);
    two(s, s);
    listed(muts);
    listed(arr);
    id(new Mut());
    id(Mut.class);
    id(new ArrayList<String>());
    Object f = (I<Mut>) null;
    I<Mut> g = new I<Mut>() {};
    I<Mut> h = new I<>() {};
  }
}
