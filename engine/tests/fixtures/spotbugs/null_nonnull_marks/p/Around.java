package p;
import javax.annotation.CheckForNull;
import javax.annotation.ParametersAreNonnullByDefault;
@ParametersAreNonnullByDefault
public class Around {
    @CheckForNull static Object ms() { return null; }
    void a() { class L { void q(Object o) {} void w() { q(ms()); } } new L().q(ms()); }
    void b() { Object o = new Object() { void q(Object o) {} void w() { q(ms()); } }; }
    class M { void q(Object o) {} void w() { class N { void z() { q(ms()); } } } }
    void c() { @ParametersAreNonnullByDefault class L2 { void q(Object o) {} void w() { q(ms()); } } }
}
