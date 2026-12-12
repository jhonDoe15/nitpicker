package inf;

import java.io.IOException;
import java.util.List;

class Undecided {
  void calls(Methods methods, List<String> names) throws IOException {
    methods.one(1, methods.same("x"));
    Methods.both(1, names);
    String back = methods.returned(1);
    Integer other = methods.returned(1);
    methods.thrown(1);
    methods.spread(1, "a");
    methods.spread(1);
    methods.two(1, 2, "s");
  }
}
