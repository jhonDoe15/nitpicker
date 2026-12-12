import com.google.errorprone.annotations.Immutable;

@Immutable
interface I {
  int f();
}

class Test {
  int x;
  I one =
      new I() {
        public int f() {
          return x++;
        }
      };
  I two = () -> x++;
}
