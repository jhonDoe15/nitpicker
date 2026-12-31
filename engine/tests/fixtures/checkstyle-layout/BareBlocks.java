class Bl {
  void a() {
    { foo(); }
    {
      foo();
    }
    if (x) {
      { foo(); }
      {
        foo();
      }
    }
    switch (k) {
      case 1 -> {
        { foo(); }
        foo();
      }
      case 2 -> {
        {
          foo();
        }
      }
      default -> foo();
    }
    int r = switch (k) {
      case 1 -> {
        { foo(); }
        yield 1;
      }
      case 2 -> {
        {
          foo();
        }
        yield 1;
      }
      default -> 1;
    };
    r = switch (k) {
      case 1:
        { foo(); }
        {
          foo();
        }
        yield 2;
      case 2: {
        { foo(); }
        yield 2;
      }
      default:
        yield 1;
    };
    f(() -> {
      { foo(); }
      {
        foo();
      }
    });
    for (;;) {
      { foo(); }
    }
    lab: {
      foo();
    }
    lab:
    {
      foo();
    }
    synchronized (x) {
      { foo(); }
    }
    try {
      { foo(); }
    } finally {
      { foo(); }
    }
    { { foo(); } }
    {
      { foo(); }
    }
  }
}
