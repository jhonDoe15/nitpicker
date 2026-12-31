class EmptyBodies {
    void f() {
        do ; while (true);
        do
      ;
        while (true);
        do
            ;
        while (true);
        do
                ;
        while (true);
        while (a)
      ;
        while (a)
                ;
        for (;;)
      ;
        for (A a : b)
      ;
        if (a)
      ;
        else
      ;
        x:
      ;
        do // c
      ; while (a);
        do
           ;while (a);
    }
}
