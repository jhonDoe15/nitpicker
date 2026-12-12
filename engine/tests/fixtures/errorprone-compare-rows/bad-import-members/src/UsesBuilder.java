package p;

import static q.State.builder;

import q.State;

class UsesBuilder {
  void run() {
    final State.Builder builder = builder("cluster").add("x");
    builder.add("y");
  }
}
