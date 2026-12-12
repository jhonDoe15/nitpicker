package u;

import lib5.Obs;
import lib5.Stats;

class Quiet {
  static <T extends Enum<T>, S extends Obs<? super T>> void keep(Class<T> type, S observer) {}

  Stats stats = Quiet::keep;
}
