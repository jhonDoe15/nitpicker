package a.funs;

import java.io.Serializable;
import java.util.Comparator;
import java.util.List;
import java.util.function.Function;

interface One { void f(); }
interface None { }
interface Two { void f(); void g(); }
interface OneDefault { void f(); default void g() { } static void h() { } private void i() { } }
interface OnlyDefault { default void g() { } }
interface ObjectOnly { boolean equals(Object o); int hashCode(); String toString(); }
interface OneAndObject { void f(); boolean equals(Object o); int hashCode(); String toString(); }
interface OddEquals { boolean equals(String o); }
interface OddHash { int hashCode(int seed); }
interface OddClone { Object clone(); }
interface OddFinalize { void finalize(); }
@FunctionalInterface interface Marked { void f(); }
@java.lang.FunctionalInterface interface MarkedFully { void f(); }
sealed interface Shut permits Open { void f(); }
non-sealed interface Open extends Shut { }
interface Child extends One { }
interface ChildSame extends One { void f(); }
interface ChildTwo extends One { void g(); }
interface ChildDefault extends One { default void f() { } }
interface Mixed extends One, ChildDefault { }
interface MixedOther extends ChildDefault, One { }
interface Both extends One, AlsoOne { }
interface AlsoOne { void f(); }
interface Gen<T> { void f(T t); }
interface GenString extends Gen<String> { }
interface GenOverride extends Gen<String> { void f(String s); }
interface GenOverload extends Gen<String> { void f(Integer s); }
interface GenRaw extends Gen { void f(Object s); }
interface GenPass<U> extends Gen<U> { void f(U u); }
interface GenMethod { <T> void f(T t); }
interface GenMethodAgain extends GenMethod { <S> void f(S t); }
interface GenDefault extends Gen<String> { default void f(String s) { } }
interface Cmp<T> extends Comparator<T> { }
interface CmpTwo<T> extends Comparator<T> { int other(T t); }
interface Fn extends Function<String, String> { }
interface Ser extends Serializable { void f(); }
interface Lists extends List<String> { }
interface Lost extends Missing { void f(); }
interface LostOnly extends Missing { }
interface Return1 { Object f(); }
interface Return2 { String f(); }
interface ReturnBoth extends Return1, Return2 { }
interface Lst1 { void f(List<String> x); }
interface Lst2 { void f(List<Integer> x); }
interface Lst3 extends Lst1 { void f(List x); }
interface Var { void f(String... x); }
interface VarArr extends Var { void f(String[] x); }
@interface Anno { String value(); }
abstract class Abs { abstract void f(); }
class Holder {
    interface In { void f(); }
    private interface Priv { int g(int x); }
    @SuppressWarnings("PMD.ImplicitFunctionalInterface") interface Quiet { void f(); }
    void m() { interface Loc { void f(); } }
}
interface BigBase<A, B> { B apply(A a); default <C> BigBase<A, C> then(BigBase<B, C> n) { return null; } }
interface BigChild<X> extends BigBase<X, List<X>> { List<X> apply(X a); }
interface BigChildOther<X> extends BigBase<List<X>, X> { X apply(List<X> a); X applyTwo(X a); }

interface OnlyPrivate {
    private void run() {}
}

interface Takes<T> {
    void a(T t);
}

interface TakesRaw extends Takes<java.util.List<String>> {
    void a(java.util.List t);
}

interface AnswersRaw extends Takes<java.util.List<String>> {
    default void a(java.util.List t) {}
}

interface TakesAny {
    void a(Class<?> c);
}

interface TakesObject extends TakesAny {
    void a(Class<? extends Object> c);
}

interface AnswersObject extends TakesAny {
    default void a(Class<? extends Object> c) {}
}

interface Bound<T> {
    <U extends T> U a(U u, T t);
}

interface BoundText extends Bound<String> {
    <Q extends String> Q a(Q u, String t);
}

interface AnswersBound extends Bound<String> {
    default <Q extends String> Q a(Q u, String t) { return u; }
}

interface CopiesAndRuns {
    Object clone();

    void run();
}
