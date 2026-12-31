class Indented09 {
    void m582() {
        try
        {
            {
    a(); }
        }
        finally { }
    }
    void m583() {
        while (a)
        {
            {
          a();
            }
        }
    }
    void m584() {
        while (a)
        {
            { a();
}
        }
    }
    void m585() {
        a(() ->
        {
  {
                a(); }
        });
    }
    void m586() {
        do {
      {
                a();
            }
        } while (a);
    }
    void m587() {
        do {
        { a();
            }
        } while (a);
    }
    void m588() {
         try (var a = b();
            var c = d())
        {
            a();
        }
    }
    void m589() {
        try (var a = b();
            var c = d()) {
            a();
        }
    }
    void m590() {
        try (var a = b();
            var c = d())
        {
            a();
        }
                catch (A e)
        {
            b();
        }
        finally
        {
            {
                c();
            }
        }
    }
    void m591() {
        try (var a = b();
            var c = d())
        {
            a();
        }
        catch (A e)
        {
            b();
        }
        finally
        {
            {
    c();
            }
        }
    }
    void m592() {
        try (var a = b();
        var c = d())
        {
            a();
          }
    }
    void m593() {
        try (var a = b();
        var c = d())
{
            a();
        }
        catch (A e)
        {
            b();
        }
        finally
        {
            {
                c();
            }
        }
    }
    void m594() {
        try (var a = b();
        var c = d())
        {
            a();
        }
        catch (A e)
        {
            b();
        }
  finally
        {
            {
                c();
            }
        }
    }
    void m595() {
        try (
      var c = d())
        {
            a();
        }
    }
    void m596() {
        try (
            var c = d()) {
            a();
        }
    }
    void m597() {
        try (
            var c = d())
        {
            a();
        }
        catch (A e)
         {
            b();
        }
        finally
        {
            {
                c();
            }
        }
    }
    void m598() {
        try (
            var c = d())
        {
            a();
        }
        catch (A e)
        {
            b();
        }
        finally
        {
            {
                c();
            }
        }
    }
    void m599() {
                try (
        var c = d()) {
            a();
        }
    }
    void m600() {
        try (
        var c = d())
        {
    a();
        }
        catch (A e)
        {
            b();
        }
        finally
        {
            {
                c();
            }
        }
    }
    void m601() {
        try (
        var c = d())
        {
            a();
        }
        catch (A e)
        {
            b();
        }
        finally
          {
            {
                c();
            }
        }
    }
    void m602() {
        try (var a = b(
            c))
{
            a();
        }
    }
    void m603() {
  try (var a = b(
            c))
        {
            a();
        }
        catch (A e)
        {
            b();
        }
        finally
        {
            {
                c();
            }
        }
    }
    void m604() {
        try (var a = b(
            c))
        {
            a();
        }
        catch (A e)
        {
      b();
        }
        finally
        {
            {
                c();
            }
        }
    }
    void m605() {
        try (var a = b(
            c))
        {
            a();
        }
        catch (A e)
        {
            b();
        }
        finally
        {
            {
                c();
            }
        }
    }
    void m606() {
        try (var a = b(
         c)) {
            a();
        }
    }
    void m607() {
        try (var a = b(
        c))
        {
            a();
            }
        catch (A e)
        {
            b();
        }
        finally
        {
            {
                c();
            }
        }
    }
    void m608() {
        try (var a = b(
        c))
        {
            a();
        }
        catch (A e)
        {
            b();
        }
        finally
        {
                {
                c();
            }
        }
    }
    void m609() {
        try (a;
            b)
        {
    a();
        }
    }
    void m610() {
        try (a;
          b)
        {
            a();
        }
        catch (A e)
        {
            b();
        }
        finally
        {
            {
                c();
            }
        }
    }
    void m611() {
        try (a;
            b)
        {
            a();
        }
        catch (A e)
        {
            b();
}
        finally
        {
            {
                c();
            }
        }
    }
    void m612() {
  try (a;
        b)
        {
            a();
        }
    }
    void m613() {
        try (a;
        b) {
      a();
        }
    }
    void m614() {
        try (a;
        b)
        {
            a();
        }
        catch (A e)
        {
            b();
        }
        finally
        {
            {
                c();
            }
        }
    }
    void m615() {
        try (a;
        b)
        {
            a();
        }
        catch (A e)
        {
            b();
        }
        finally
        {
            {
         c();
            }
        }
    }
    void m616() {
        try
        (var a = b())
        {
            a();
            }
    }
    void m617() {
                class Z
        {
            int z = 1;
        }
    }
    void m618() {
    static class Z
        {
            int z = 1;
        }
    }
    void m619() {
          @A class Z
        {
            int z = 1;
        }
    }
    void m620() {
interface Z
        {
            int z = 1;
        }
    }
    void m621() {
  @A interface Z
        {
            int z = 1;
        }
    }
    void m622() {
      enum Z
        {
            C;
        }
    }
    void m623() {
        @A enum Z
        {
            C;
        }
    }
    void m624() {
         record Z(int a)
        {
            static int z = 1;
        }
    }
    void m625() {
            @A record Z(int a)
        {
            static int z = 1;
        }
    }
    void m626() {
                new A()
        {
            int a;
            void f()
            {
                {
                    a();
                }
            }
        };
    }
}
