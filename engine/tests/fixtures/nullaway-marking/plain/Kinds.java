package plain;

interface Kinds {
  class Inside {}
}

enum Shade {
  LIGHT
}

record Point(int x, int y) {}

@interface Marker {}

class Second {
  class Member {}

  Runnable task = new Runnable() {
    public void run() {}
  };
}
