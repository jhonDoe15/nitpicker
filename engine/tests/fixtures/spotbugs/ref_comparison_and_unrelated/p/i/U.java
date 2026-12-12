package p.i;
interface J1 {}
interface J2 {}
enum Plain { A, B }
enum Bodied { A { int x() { return 1; } }, B }
enum Bodied2 implements J2 { A { }, B }
record Rec(int a) {}
public class U {
  Object of;
  boolean plain_j(Object o) { return (Object) (Plain) o == (Object) (J1) of; }
  boolean bodied_j(Object o) { return (Object) (Bodied) o == (Object) (J1) of; }
  boolean bodied2_j(Object o) { return (Object) (Bodied2) o == (Object) (J1) of; }
  boolean rec_j(Object o) { return (Object) (Rec) o == (Object) (J1) of; }
  boolean state_j(Object o) { return (Object) (Thread.State) o == (Object) (J1) of; }
  boolean unit_j(Object o) { return (Object) (java.util.concurrent.TimeUnit) o == (Object) (J1) of; }
  boolean plain_plain(Object o) { return (Object) (Plain) o == (Object) (Bodied) of; }
}
