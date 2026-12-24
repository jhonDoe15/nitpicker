import java.util.List;

class Pairs {
  void measured(List<String> args, List<String> wanted) {
    args.removeIf(String::isEmpty);
    if (args.size() != wanted.size()) {
      return;
    }
    for (int i = 0; i < args.size(); i++) {
      use(args.get(i), wanted.get(i));
    }
  }

  void eitherWay(List<String> args, List<String> wanted, boolean strict) {
    args.removeIf(String::isEmpty);
    if (strict || wanted.size() != args.size()) throw new IllegalStateException();
    for (int i = 0; i < args.size(); i++) {
      use(args.get(i), wanted.get(i));
    }
  }

  void onlyLogged(List<String> args, List<String> wanted) {
    args.removeIf(String::isEmpty);
    if (args.size() != wanted.size()) {
      use("uneven", "");
    }
    for (int i = 0; i < args.size(); i++) {
      use(args.get(i), wanted.get(i));
    }
  }

  void oneBranch(List<String> args, List<String> wanted, boolean strict) {
    args.removeIf(String::isEmpty);
    if (strict) {
      if (args.size() != wanted.size()) return;
    }
    for (int i = 0; i < args.size(); i++) {
      use(args.get(i), wanted.get(i));
    }
  }

  void shrunk(List<String> args, List<String> wanted) {
    if (args.size() != wanted.size()) return;
    args.removeIf(String::isEmpty);
    for (int i = 0; i < args.size(); i++) {
      use(args.get(i), wanted.get(i));
    }
  }

  void replaced(List<String> args, List<String> wanted, List<String> raw) {
    args.removeIf(String::isEmpty);
    if (args.size() != wanted.size()) return;
    wanted = raw;
    for (int i = 0; i < args.size(); i++) {
      use(args.get(i), wanted.get(i));
    }
  }

  void dequeShrunk(List<String> args, List<String> wanted) {
    args.removeIf(String::isEmpty);
    if (args.size() != wanted.size()) return;
    wanted.removeFirst();
    for (int i = 0; i < args.size(); i++) {
      use(args.get(i), wanted.get(i));
    }
  }

  void aliased(List<String> args, List<String> wanted) {
    args.removeIf(String::isEmpty);
    if (args.size() != wanted.size()) return;
    List<String> alias = wanted;
    alias.remove(0);
    for (int i = 0; i < args.size(); i++) {
      use(args.get(i), wanted.get(i));
    }
  }

  void handedOff(List<String> args, List<String> wanted) {
    args.removeIf(String::isEmpty);
    if (args.size() != wanted.size()) return;
    java.util.Collections.addAll(wanted, "a");
    for (int i = 0; i < args.size(); i++) {
      use(args.get(i), wanted.get(i));
    }
  }

  void referenced(List<String> args, List<String> wanted) {
    args.removeIf(String::isEmpty);
    if (args.size() != wanted.size()) return;
    args.forEach(wanted::add);
    for (int i = 0; i < args.size(); i++) {
      use(args.get(i), wanted.get(i));
    }
  }

  void lambdaLater(List<String> args, List<String> wanted) {
    args.removeIf(String::isEmpty);
    Runnable t = () -> wanted.remove(0);
    if (args.size() != wanted.size()) return;
    t.run();
    for (int i = 0; i < args.size(); i++) {
      use(args.get(i), wanted.get(i));
    }
  }

  void use(String a, String b) {}
}
