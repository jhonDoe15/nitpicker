package p;
import java.util.*;
class Enc<T> {
    class In<S> { class Deep { } }
    static class St<S> { }
    class Plain { }
    Date z1; List z2; Map z3;
    In<Date> a; Enc<T>.In<Date> b;
    Enc<Date>.In<Date> c; Enc<List>.In<Date> d;
    Enc.St<Date> e; St<Date> f;
    Plain g; Enc.Plain h; Enc<T>.Plain i; Enc<Date>.Plain j; p.Enc<Date>.Plain k;
    In<Date>.Deep l; Enc<T>.In<Date>.Deep m; Enc<Date>.In<Date>.Deep n;
}
class Enc2 extends Enc<String> { Plain a; Enc<String>.Plain b; Enc.Plain c; In<Date> d; Enc<String>.In<Date> e; In f; Enc.In g; Date z1; }
class Enc3 { Enc.Plain c; Enc<Date>.Plain h; Enc<Date>.Plain i; Enc.In j; Date z1; }
