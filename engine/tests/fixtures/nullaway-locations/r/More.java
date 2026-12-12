package r;

import java.io.IOException;
import java.util.List;
import java.util.function.IntFunction;
import org.jspecify.annotations.NonNull;
import org.jspecify.annotations.Nullable;

interface More extends @Nullable Runnable {
  @Nullable int CONSTANT = 1;

  List<@Nullable ?> a = null, b = null;

  class Impl {
    @Nullable int x, y;
    List<@NonNull ?> p, q;
    String @Nullable [] r, s;

    void m() throws IOException {
      @Nullable int i = 0, j = 1;
      for (@Nullable int k = 0, l = 0; k < 1; k++) {}
      try {
        throw new IOException();
      } catch (IllegalStateException | @Nullable IOException e) {
      } catch (RuntimeException | @Nullable @NonNull Error e) {
      }
      IntFunction<String> f = (@Nullable int v) -> "";
      Object made = new Object() {
        @Nullable int inAnonymous;
      };
      record Local(@Nullable int z) {
        @Nullable Local {
        }
      }
      List.<@Nullable String>of();
      Object arr = new String @Nullable [] @NonNull [] {};
      Object arr2 = new String[] @Nullable [] {};
      Object arr3 = new String[1] @Nullable [];
    }

    void spread(String @Nullable ... a) {}

    void spread2(int @Nullable ... a) {}

    void spread3(@Nullable String @NonNull ... a) {}
  }
}
