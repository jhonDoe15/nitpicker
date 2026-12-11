package p;

import java.io.*;
import java.sql.*;

public class Z {
    static void useW(Writer w) { }
    static void useR(Reader r) { }
    static void useO(OutputStream o) { }
    static void useS(Statement s) { }
    Z() { }
    Z(Writer w) { }
    Z(Reader r) { }
    Z(OutputStream o) { }
    void bw2(String s, Writer w) throws Exception { new FileWriter(s); new FileWriter(s); new BufferedWriter(w); }
    void br2(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); new BufferedReader(r); }
    void zw2(String s, Writer w) throws Exception { new FileWriter(s); new FileWriter(s); new Z(w); }
    void zr2(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); new Z(r); }
    void sw2(String s, Writer w) throws Exception { new FileWriter(s); new FileWriter(s); useW(w); }
    void sr2(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); useR(r); }
    void zo2(String s, OutputStream o) throws Exception { new FileOutputStream(s); new FileOutputStream(s); new Z(o); }
    void so2(String s, OutputStream o) throws Exception { new FileOutputStream(s); new FileOutputStream(s); useO(o); }
    void bo2(String s, OutputStream o) throws Exception { new FileOutputStream(s); new FileOutputStream(s); new BufferedOutputStream(o); }
    void ss2(Connection c, Statement t) throws Exception { c.createStatement(); c.createStatement(); useS(t); }
    void wc2(String s, Writer w) throws Exception { new FileWriter(s); new FileWriter(s); w.close(); }
    void rc2(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); r.close(); }
    void zw3(String s, Writer w) throws Exception { new FileWriter(s); new FileWriter(s); new FileWriter(s); new Z(w); }
    void zr3(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); new FileReader(s); new Z(r); }
}
