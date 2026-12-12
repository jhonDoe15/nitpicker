package p;

import static java.util.EnumSet.copyOf;

import java.util.EnumSet;
import java.util.concurrent.TimeUnit;

class UsesCopy {
  EnumSet<TimeUnit> run(EnumSet<TimeUnit> all) {
    return copyOf(all);
  }
}
