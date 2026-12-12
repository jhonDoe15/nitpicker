package p.a;

import java.math.BigDecimal;
import java.math.BigInteger;
import java.io.File;
import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.locks.*;

public class A {
    void trim(String s) { s.trim(); }
    void toUpper(String s) { s.toUpperCase(); }
    void replace(String s) { s.replace('a', 'b'); }
    void concat(String s) { s.concat("x"); }
    void bigAdd(BigDecimal a, BigDecimal b) { a.add(b); }
    void bigInt(BigInteger a) { a.negate(); }
    void exc() { new IllegalStateException("x"); }
    void exc2() { new RuntimeException(); }
    void err() { new Error("e"); }
    void exc3() { new Exception("e"); }
    void ownExc() { new MyExc(); }
    void thr() { new Throwable(); }
    void fileDelete(File f) { f.delete(); }
    void fileMk(File f) { f.mkdir(); }
    void lockTry(Lock l) { l.tryLock(); }
    void queueOffer(BlockingQueue<String> q) { q.offer("x"); }
    void submit(ExecutorService e) { e.submit(() -> {}); }
    void await(CountDownLatch c) throws InterruptedException { c.await(1, TimeUnit.SECONDS); }
    void cond(Condition c) throws InterruptedException { c.await(1, TimeUnit.SECONDS); }
    void sem(Semaphore s) { s.tryAcquire(); }
    void ownCrv(B b) { b.check(); }
    void ownPlain(B b) { b.plain(); }
    void stringValueOf(int x) { String.valueOf(x); }
    void integerParse(String s) { Integer.parseInt(s); }
    void listGet(List<String> l) { l.get(0); }
    void mapGet(Map<String, String> m) { m.get("x"); }
    void sbToString(StringBuilder b) { b.toString(); }
    void opt(Optional<String> o) { o.isPresent(); }
    void stream(List<String> l) { l.stream().map(String::trim); }
    void localDate(java.time.LocalDate d) { d.plusDays(1); }
    void instant(java.time.Instant d) { d.plusSeconds(1); }
    void subString(String s) { s.substring(1); }
    void readInput(java.io.InputStream in, byte[] b) throws java.io.IOException { in.read(b); }
    void skip(java.io.InputStream in) throws java.io.IOException { in.skip(3); }
    void enumValueOf(String s) { TimeUnit.valueOf(s); }
    void threadNew() { new Thread(); }
    void objectNew() { new Object(); }
    void stringNew() { new String("x"); }
    void dateFormat(java.text.DateFormat f, Date d) { f.format(d); }
    void matcher(java.util.regex.Pattern p, String s) { p.matcher(s); }
    void matches(java.util.regex.Matcher m) { m.matches(); }
    void excInTry() { try { new IllegalArgumentException(); } catch (Exception e) { } }
}

class MyExc extends RuntimeException {}

class B {
    @javax.annotation.CheckReturnValue
    int check() { return 1; }
    int plain() { return 1; }
}
