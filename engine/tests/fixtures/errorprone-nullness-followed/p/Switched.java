package p;

class Switched {
  void run(int state) {
    switch (state) {
      case 0:
        Item response = next();
        if (response == null) {
          return;
        }
        break;
      default:
        response = next();
        if (response == null) {
          return;
        }
    }
  }

  Item next() {
    return new Item();
  }
}
