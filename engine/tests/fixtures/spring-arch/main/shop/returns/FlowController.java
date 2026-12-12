package shop.returns;

import java.util.List;
import java.util.Optional;
import java.util.function.Supplier;
import org.example.web.BaseAdvice;
import org.springframework.http.HttpStatus;
import org.springframework.web.bind.annotation.ExceptionHandler;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.ResponseStatus;
import org.springframework.web.bind.annotation.RestController;
import org.springframework.web.bind.annotation.RestControllerAdvice;

interface FlowApi {
  @GetMapping("/flows/api")
  String api();
}

interface Step {
  void run();
}

@RestController
public class FlowController implements FlowApi {
  private final FlowService service = new FlowService();
  private final Step step = new FailingStep();

  @Override
  public String api() {
    step.run();
    return "api";
  }

  @GetMapping("/flows/caught")
  public String caught() {
    try {
      throw new FlowFailed();
    } catch (IllegalStateException wrong) {
      return "caught";
    }
  }

  @GetMapping("/flows/finally")
  public String guarded() {
    try {
      throw new FlowFailed();
    } finally {
      service.close();
    }
  }

  @GetMapping("/flows/supplier")
  public String supplier() {
    Supplier<RuntimeException> failure = () -> new FlowLost();
    return Optional.<String>empty().orElseThrow(failure);
  }

  @GetMapping("/flows/each")
  public String each() {
    List.of(1, 2).forEach(value -> service.process(value));
    return "each";
  }

  @GetMapping("/flows/mapped")
  public String mapped() {
    return Optional.of(1).map(service::convert).orElse("none");
  }

  @GetMapping("/flows/deep")
  public String deep() {
    return service.one();
  }

  @GetMapping("/flows/stored")
  public String stored() {
    RuntimeException failure = new FlowStored();
    throw failure;
  }

  @GetMapping("/flows/statused")
  public String statused() {
    throw new FlowMarked();
  }

  @GetMapping("/flows/local")
  public String local() {
    throw new FlowLocal();
  }

  @GetMapping("/flows/advised")
  public String advised() {
    if (service.toString().isEmpty()) {
      throw new FlowAdvised();
    }
    throw new FlowOther();
  }

  @GetMapping("/flows/built")
  public String built() {
    return new FlowWorker().toString();
  }

  @ExceptionHandler(FlowLocal.class)
  String onLocal(FlowLocal error) {
    return "local";
  }
}

class FailingStep implements Step {
  public void run() {
    throw new FlowStepFailed();
  }
}

class FlowService {
  void close() {}

  void process(Integer value) {
    throw new FlowFailed();
  }

  String convert(Integer value) {
    throw new FlowConverted();
  }

  String one() {
    return two();
  }

  String two() {
    return three();
  }

  String three() {
    return four();
  }

  String four() {
    if (toString().isEmpty()) {
      throw new FlowFour();
    }
    return five();
  }

  String five() {
    throw new FlowFive();
  }
}

class FlowWorker {
  FlowWorker() {
    throw new FlowFailed();
  }
}

@RestControllerAdvice
class FlowAdvice extends BaseAdvice {
  @ExceptionHandler({FlowAdvised.class, FlowStepFailed.class})
  String advised(RuntimeException error) {
    return "advised";
  }
}

class FlowFailed extends RuntimeException {}

class FlowLost extends RuntimeException {}

class FlowStored extends RuntimeException {}

class FlowConverted extends RuntimeException {}

class FlowFour extends RuntimeException {}

class FlowFive extends RuntimeException {}

class FlowLocal extends RuntimeException {}

class FlowAdvised extends RuntimeException {}

class FlowOther extends IllegalStateException {}

class FlowStepFailed extends RuntimeException {}

@ResponseStatus(HttpStatus.GONE)
class FlowBase extends RuntimeException {}

class FlowMarked extends FlowBase {}
