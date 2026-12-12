import java.util.List;
class Sb {
  String url(String root, String reason) {
    if (root.endsWith("/")) root = root + "*";
    else root = root + "/*";
    String msg = "failed";
    msg += ": " + reason;
    return root + msg;
  }
  String join(List<String> parts) {
    String s = "";
    for (String p : parts) { s += p; }
    return s;
  }
  String joinWhile(List<String> parts) {
    String s = "";
    int i = 0;
    while (i < parts.size()) { s = s + parts.get(i); i++; }
    return s;
  }
  String inLoopLocal(List<String> parts) {
    StringBuilder b = new StringBuilder();
    for (String p : parts) { String t = "<"; t += p; b.append(t); }
    return b.toString();
  }
  String field = "";
  void lambda(List<String> parts) {
    parts.forEach(p -> { field += p; });
  }
}
