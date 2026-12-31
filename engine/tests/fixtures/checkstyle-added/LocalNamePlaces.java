class LocalNamePlaces {
  void f() {
    try { } catch (Exception A_a) { }
    try { } catch (final E | F B_b) { }
    try (C_c) { }
    try (a.D_d) { }
    try (var F_f = f; ) { }
    for (@A final var G_g : x) { }
    final var H_h = 1;
    final class I_i { final int J_j = 1; }
    final int
      K_k = 1;
    final int L_l;
    final A<B> M_m = 1, N_n[] = 1;
    for (final int O_o = 0, P_p = 1; ; ) { }
    try (var _a = f) { }
    if (x) { final int Q_q = 1; }
    x: { final int R_r = 1; }
    final int aé = 1, a1 = 1, éa = 2;
  }
  LocalNamePlaces() { final int T_t = 1; }
  enum E { A { final int U_u = 1; void f() { final int V_v = 1; } }; final int W_w = 1; }
  Runnable r = () -> { final int X_x = 1; };
  @interface N { int Y_y = 1; }
}
