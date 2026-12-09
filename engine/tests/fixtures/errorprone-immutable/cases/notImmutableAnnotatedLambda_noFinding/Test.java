import java.util.ArrayList;
import java.util.List;
import java.util.function.Function;

class Test {
  void test(Function<Integer, Integer> f) {
    List<Integer> xs = new ArrayList<>();
    test(x -> xs.get(x));
  }
}
