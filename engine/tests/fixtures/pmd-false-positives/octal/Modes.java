class Modes {
  void chmod(int m) {}
  void run() {
    chmod(0644);
    int mode = 0755;
    int all = 0777;
    int sticky = 01777;
    int owner = 0600;
    int n = 010;
    int id = 0123;
    int g = 070;
    long big = 0644L;
    int padded = 0100;
    int bits = 0377;
  }
}
