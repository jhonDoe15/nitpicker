public class AnonymousBody {
    Object made = new Object() {
        class Inner {
            public Inner() {}
        }

        public class Open {
            public Open() {}
        }
    };
}
