package x;;
import java.util.List;;
import java.util.Map;
;
class EmptyStatements {;
  int a;;
  ;
  void f() {
    ;
    int b;;
    for (;;) ;
    for (;;);
    while (true);
    do ; while (true);
    if (a) ; else ;
    if (a);
    { ; }
    x: ;
    switch (a) { case 1: ; case 2: break;; default: }
    switch (a) { case 1 -> { ; } default -> { } };
    try (var x = y;) { };
    synchronized (this) { ; }
    Runnable r = () -> { ; };
    for (int i : a);
    class L { }; 
    return;;
  };
  static { ; };
  enum E { A, B;; int x;; }
  enum F { A; }
  enum G { A;; }
  @interface I { int a();; }
  interface J { void f();; }
  record R(int a) { ; };
}
;;
