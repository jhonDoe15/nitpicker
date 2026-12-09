package shop.intake;

import java.util.List;
import java.util.Map;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RestController;

@RestController
public class TreeController {
  @PostMapping("/trees/plain")
  public void plain(@RequestBody Tree<String> tree) {}

  @PostMapping("/trees/listed")
  public void listed(@RequestBody List<Pair<Object>.Half<String>> halves) {}

  @PostMapping("/trees/direct")
  public void direct(@RequestBody Pair<String>.Half<Object> half) {}
}

class Tree<T> {
  public class Leaf {
    public Object loose;
  }

  public Map<String, Leaf> children;
}

class Pair<X> {
  public class Half<Y> {
    public X left;
    public Y right;
    public Object other;
  }
}
