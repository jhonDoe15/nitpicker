package shop.returns;

import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;

@RestController
public class NestedController {
  @GetMapping("/nested/anonymous")
  public String anonymous() {
    return new Object() {
      String run() {
        throw new NestedAnonymous();
      }
    }.run();
  }

  @GetMapping("/nested/local")
  public String local() {
    class Local {
      String run() {
        throw new NestedLocal();
      }
    }
    return new Local().run();
  }

  @GetMapping("/nested/constant")
  public String constant() {
    return Mode.ONE.run();
  }
}

enum Mode {
  ONE {
    String run() {
      throw new NestedConstant();
    }
  };

  abstract String run();
}

class NestedAnonymous extends RuntimeException {}

class NestedLocal extends RuntimeException {}

class NestedConstant extends RuntimeException {}
