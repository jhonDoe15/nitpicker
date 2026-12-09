package shop.state;

import java.util.ArrayList;
import java.util.List;

public class Ledger {
  private final LedgerStore store;
  private String last;

  Ledger(LedgerStore store) {
    this.store = store;
  }

  void record(String entry) {
    last = entry;
    store.add(entry);
  }
}

class LedgerStore {
  private final List<String> entries = new ArrayList<>();

  void add(String entry) {
    entries.add(entry);
  }
}

class SpecialLedger extends Ledger {
  private String special;

  SpecialLedger() {
    super(new LedgerStore());
  }

  @Override
  void record(String entry) {
    special = entry;
  }
}
