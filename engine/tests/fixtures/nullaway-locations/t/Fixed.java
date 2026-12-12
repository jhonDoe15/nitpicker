package t;

import java.util.List;
import java.util.function.IntFunction;
import org.jspecify.annotations.NonNull;
import org.jspecify.annotations.Nullable;

class Fixed {
  class In {}

  static class Holder {
    class Inner {}
  }

  List</*c*/ @Nullable /*d*/ Fixed.In> commented;
  List<@Nullable ? extends @NonNull /*c*/ Fixed.In> commentedBound;

  <@Nullable T extends /*e*/ Object> void commentedParameter() {}

  <@Nullable T extends /*e*/ Fixed.In> void commentedQualified() {}

  void m(Object o, String[][] arrays, Fixed.In[][] inners) {
    IntFunction<String[]> a = @Nullable String[]::new;
    IntFunction<int[][]> b = @Nullable int[][]::new;
    IntFunction<Holder.Inner[]> c = @Nullable Holder.Inner[]::new;
    @Nullable String d[] = null;
    @Nullable Fixed.In e, f[];
    @Nullable String g, h[];
    for (@Nullable String i[] : arrays) {}
    for (@Nullable Fixed.In j[] : inners) {}
    Object k = (@Nullable /*c*/ int) 1;
    Object l = (@Nullable /*c*/ String[]) o;
    @org.jspecify.annotations./*c*/Nullable int n = 0;
  }

  void spread(@Nullable int @NonNull ... values) {}
}
