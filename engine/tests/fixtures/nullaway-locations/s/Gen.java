package s;

import java.util.List;
import org.jspecify.annotations.Nullable;

class Gen<T> {
  class In {}


  Gen(int x) {
    Object a = new List<@Nullable ?>[3];
    Object b = new @Nullable Gen.In[1];
    Object c = new Gen<String>(0).new @Nullable In();
    @Nullable	int tab = 0;
    @Nullable /* note */ int commented = 0;
    @look.Nullable Integer other = null;
  }

  <V extends @Nullable Gen<String>.In> void bound() {}

  interface I {
    default @Nullable int m() {
      return 0;
    }
  }

  enum E {
    @Nullable A {
    }
  }

  record P(String s) {}

}
