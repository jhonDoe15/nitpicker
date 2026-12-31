class Try {
  void a() throws Exception
  {
    try (var a = open();
        var b = open())
    {
      foo();
    }
    try (var a = open();
      var b = open())
    {
      foo();
    }
    try (
      var a = open();
      var b = open())
    {
      foo();
    }
    try (
      var a = open();
      var b = open()
    )
    {
      foo();
    }
    foo();
    {
      foo();
    }
    f(() ->
    {
      {
        foo();
      }
      foo();
    });
  }
}
