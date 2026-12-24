package passes;

import java.util.List;
import passes.values.*;

public class Ctx {
  public final Index index = new Index();
  private final Clock clock = time -> time < 0;
  public Index next = new Index();
  public final Money price = new Money();
  public final Fee fee = new Fee();
  public final Weight weight = new Weight();
  public final Address address = new Address("nl");
  public final Mode mode = Mode.FAST;
  public final String name = "main";
  public final List<String> tags = List.of();

  public Clock getClock() {
    return clock;
  }

  public boolean ready() {
    return !tags.isEmpty() && index.knows(name);
  }
}
