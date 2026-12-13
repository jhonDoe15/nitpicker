package q;

public class Props {
	public static class Accesslog {
		public Format getFormat() {
			return Format.A;
		}

		public enum Format {
			A, B
		}

		public static class Inner {
		}
	}
}
