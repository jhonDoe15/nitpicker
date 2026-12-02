package g09;
import java.io.*;
import java.sql.Connection;
import java.sql.Statement;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
class C {
 static class Task implements Runnable {
  private final Connection connection;
  private final InputStream in;
  Task(Connection connection, InputStream in) {
   this.connection = connection;
   this.in = in;
  }
  public void run() {
   try {
    in.read();
   } catch (Exception e) {
    throw new RuntimeException(e);
   }
  }
 }
 void start(Connection connection, InputStream in, Statement st, PrintWriter w) throws Exception {
  ExecutorService pool = Executors.newFixedThreadPool(2);
  pool.execute(new Task(connection, in));
  pool.execute(new Task(connection, in));
  new Thread(new Task(connection, in)).start();
  new Thread(() -> {
   try {
    st.execute("a");
   } catch (Exception e) {
    throw new RuntimeException(e);
   }
  }).start();
  new Thread(() -> {
   try {
    st.execute("b");
   } catch (Exception e) {
    throw new RuntimeException(e);
   }
  }).start();
  st.execute("c");
  Runnable r = () -> w.println("x");
  new Thread(r).start();
  new Thread(r).start();
  w.println("y");
 }
}
