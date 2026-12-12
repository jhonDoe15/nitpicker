package q;

import p.Api;
import p.Old;
import static p.Api.LIMIT;
import static p.Api.label;

public class User extends Old implements Api.Shape {
    Old field = new Old();
    Api.Nested nested;
    void use(Api api) {
        api.label();
        Api.label(null);
        Api.label(java.util.List.of(), 1, 2);
        api.pick(null, null);
        int a = Api.count + Api.gone + LIMIT + Api.LIMIT;
        new Api();
        new Api(1);
        new Api("x");
        api.doc();
        new Api.Holder().hold();
        Runnable r = api::label;
        java.util.function.Supplier<Api> s = Api::new;
        Integer boxed = new Integer(5);
        Thread.currentThread().stop();
        new java.util.Date(2020, 1, 1);
        Old.COUNT++;
        new Api.Nested().work();
    }
    @Override
    public void run() {}
    @Deprecated
    void quiet(Api api) { api.label(); api.pick(null, null); Api.gone = 2; }
}
class Child extends Api {
    @Override
    public void label() {}
    @Override
    public void doc() {}
}
@Deprecated
class Quiet {
    void use(Api api) { api.label(); Api.gone = 1; Old o = null; }
    class In { void use(Api api) { api.label(); } }
}
class Anonymous {
    Object a = new p.Api() { };
    Object b = new p.Api(1) { };
    Object c = new p.Api("x") { };
    Runnable d = new Runnable() { public void run() {} };
}
@Deprecated
class QuietChild extends p.Old {
    QuietChild() { super(); }
}
class Single {
    @SuppressWarnings("deprecation") @Deprecated int a, b;
    void f(@Deprecated int x) { @Deprecated int y = 1, z = 2; }
    @java.lang.Deprecated
    void g() { @Deprecated int quiet = 0; }
}
