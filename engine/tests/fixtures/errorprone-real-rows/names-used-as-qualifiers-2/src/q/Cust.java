package q;

import q.Props.Accesslog;

class Cust {
	void use(Props.Accesslog properties) {
		if (Accesslog.Format.A.equals(properties.getFormat())) {
			return;
		}
	}

	Accesslog.Inner make(Props.Accesslog other) {
		return new Accesslog.Inner();
	}
}
