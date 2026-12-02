public class S39SstesHandAssign {
  int out;

  void assignmentSwitch(int day) {
    switch (day) {
      case 1:
        out = 10;
        break;
      case 2:
        out = 20;
        break;
      default:
        throw new IllegalStateException();
    }
  }

  void compoundAssignment(int day) {
    switch (day) {
      case 1:
        out += 10;
        break;
      default:
        out += 20;
        break;
    }
  }
}
