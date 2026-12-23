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

  void use(String a, String b) {}
}
