int count(int n) {
  return n < 2 ? 1 : count(n - 1);
}

int count(String text) {
  return count(text);
}

int count(int a, int b) {
  return count(a);
}

void again() {
  Runnable run = () -> again();
  new Object() {
    void inner() {
      inner();
      again();
    }
  };
  this.again();
}

void main() {}
