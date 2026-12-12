package d;
import javax.annotation.CheckForNull;
public class Local {
    @CheckForNull static Object ms() { return null; }
    void a() { class L { void q(Object o) {} void w() { q(ms()); } } new L().q(ms()); }
    void b() { Object o = new Object() { void q(Object o) {} void w() { q(ms()); } }; }
}
