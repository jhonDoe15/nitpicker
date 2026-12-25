import java.util.List;
class Once {
  String breaks(List<String> parts) {
    String s = "";
    for (String p : parts) { if (p.isEmpty()) { s += p; break; } }
    return s;
  }
  String returns(List<String> parts) {
    String s = "";
    for (String p : parts) { if (p.isEmpty()) { s += p; return s; } }
    return s;
  }
  String throwsAfter(List<String> parts) {
    String s = "bad: ";
    for (String p : parts) { if (p.isEmpty()) { s += p; throw new IllegalStateException(s); } }
    return s;
  }
  String breaksInAnotherBranch(List<String> parts) {
    String s = "";
    for (String p : parts) { if (p.isEmpty()) { break; } s += p; }
    return s;
  }
  String leavesTheSwitchOnly(List<String> parts) {
    String s = "";
    for (String p : parts) { switch (p) { case "a": s += p; break; default: } }
    return s;
  }
  String leavesTheInnerLoopOnly(List<List<String>> groups) {
    String s = "";
    for (List<String> group : groups) { for (String p : group) { s += p; break; } }
    return s;
  }
}
