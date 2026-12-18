package v;

public enum Mem {
	DN {
		@Override
		public String a() {
			return b();
		}

		protected String b() {
			return "x";
		}

		protected int count;
	},
	UID {
		@Override
		public String a() {
			return "y";
		}
	};

	public abstract String a();

	protected void shared() {
	}

	Object make() {
		return new Object() {
			protected void inner() {
			}
		};
	}

	static final class Fin {
		protected void f() {
		}
	}

	record Rec(int a) {
		protected void g() {
		}
	}
}
