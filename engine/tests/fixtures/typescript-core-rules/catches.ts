export function f0() { try { a(); } catch (e) { throw new Error("x"); } }
export function f1() { try { a(); } catch (e) { const f = () => { throw new Error("x"); }; } }
export function f2() { try { a(); } catch (e) { try { y(); } catch (e) { throw new Error("x"); } } }
export function f3() { try { a(); } catch (e) { { let e = 1; throw new Error("x"); } } }
export function f4() { try { a(); } catch (e) { class Q { static { throw new Error("x"); } } } }
export function f5() { try { a(); } catch (e) { throw new Error("x", { cause: e }); } }
export function f6() { try { a(); } catch (e) { const f = () => { throw new Error("x", { cause: e }); }; } }
export function f7() { try { a(); } catch (e) { try { y(); } catch (e) { throw new Error("x", { cause: e }); } } }
export function f8() { try { a(); } catch (e) { { let e = 1; throw new Error("x", { cause: e }); } } }
export function f9() { try { a(); } catch (e) { class Q { static { throw new Error("x", { cause: e }); } } } }
export function f10() { try { a(); } catch (e) { throw new Error("x", { cause: err }); } }
export function f11() { try { a(); } catch (e) { const f = () => { throw new Error("x", { cause: err }); }; } }
export function f12() { try { a(); } catch (e) { try { y(); } catch (e) { throw new Error("x", { cause: err }); } } }
export function f13() { try { a(); } catch (e) { { let e = 1; throw new Error("x", { cause: err }); } } }
export function f14() { try { a(); } catch (e) { class Q { static { throw new Error("x", { cause: err }); } } } }
export function f15() { try { a(); } catch (e) { throw new Error("x", { cause }); } }
export function f16() { try { a(); } catch (e) { const f = () => { throw new Error("x", { cause }); }; } }
export function f17() { try { a(); } catch (e) { try { y(); } catch (e) { throw new Error("x", { cause }); } } }
export function f18() { try { a(); } catch (e) { { let e = 1; throw new Error("x", { cause }); } } }
export function f19() { try { a(); } catch (e) { class Q { static { throw new Error("x", { cause }); } } } }
export function f20() { try { a(); } catch (e) { throw new Error("x", { cause: other }); } }
export function f21() { try { a(); } catch (e) { const f = () => { throw new Error("x", { cause: other }); }; } }
export function f22() { try { a(); } catch (e) { try { y(); } catch (e) { throw new Error("x", { cause: other }); } } }
export function f23() { try { a(); } catch (e) { { let e = 1; throw new Error("x", { cause: other }); } } }
export function f24() { try { a(); } catch (e) { class Q { static { throw new Error("x", { cause: other }); } } } }
export function f25() { try { a(); } catch (e) { throw new Error("x", { ...opts }); } }
export function f26() { try { a(); } catch (e) { const f = () => { throw new Error("x", { ...opts }); }; } }
export function f27() { try { a(); } catch (e) { try { y(); } catch (e) { throw new Error("x", { ...opts }); } } }
export function f28() { try { a(); } catch (e) { { let e = 1; throw new Error("x", { ...opts }); } } }
export function f29() { try { a(); } catch (e) { class Q { static { throw new Error("x", { ...opts }); } } } }
export function f30() { try { a(); } catch (e) { throw new Error("x", { ...opts, cause: e }); } }
export function f31() { try { a(); } catch (e) { const f = () => { throw new Error("x", { ...opts, cause: e }); }; } }
export function f32() { try { a(); } catch (e) { try { y(); } catch (e) { throw new Error("x", { ...opts, cause: e }); } } }
export function f33() { try { a(); } catch (e) { { let e = 1; throw new Error("x", { ...opts, cause: e }); } } }
export function f34() { try { a(); } catch (e) { class Q { static { throw new Error("x", { ...opts, cause: e }); } } } }
export function f35() { try { a(); } catch (e) { throw new Error("x", { cause: e, ...opts }); } }
export function f36() { try { a(); } catch (e) { const f = () => { throw new Error("x", { cause: e, ...opts }); }; } }
export function f37() { try { a(); } catch (e) { try { y(); } catch (e) { throw new Error("x", { cause: e, ...opts }); } } }
export function f38() { try { a(); } catch (e) { { let e = 1; throw new Error("x", { cause: e, ...opts }); } } }
export function f39() { try { a(); } catch (e) { class Q { static { throw new Error("x", { cause: e, ...opts }); } } } }
export function f40() { try { a(); } catch (e) { throw Error("x"); } }
export function f41() { try { a(); } catch (e) { const f = () => { throw Error("x"); }; } }
export function f42() { try { a(); } catch (e) { try { y(); } catch (e) { throw Error("x"); } } }
export function f43() { try { a(); } catch (e) { { let e = 1; throw Error("x"); } } }
export function f44() { try { a(); } catch (e) { class Q { static { throw Error("x"); } } } }
export function f45() { try { a(); } catch (e) { throw new TypeError("x"); } }
export function f46() { try { a(); } catch (e) { const f = () => { throw new TypeError("x"); }; } }
export function f47() { try { a(); } catch (e) { try { y(); } catch (e) { throw new TypeError("x"); } } }
export function f48() { try { a(); } catch (e) { { let e = 1; throw new TypeError("x"); } } }
export function f49() { try { a(); } catch (e) { class Q { static { throw new TypeError("x"); } } } }
export function f50() { try { a(); } catch (e) { throw new AggregateError([], "x"); } }
export function f51() { try { a(); } catch (e) { const f = () => { throw new AggregateError([], "x"); }; } }
export function f52() { try { a(); } catch (e) { try { y(); } catch (e) { throw new AggregateError([], "x"); } } }
export function f53() { try { a(); } catch (e) { { let e = 1; throw new AggregateError([], "x"); } } }
export function f54() { try { a(); } catch (e) { class Q { static { throw new AggregateError([], "x"); } } } }
export function f55() { try { a(); } catch (e) { throw new AggregateError([], "x", { cause: e }); } }
export function f56() { try { a(); } catch (e) { const f = () => { throw new AggregateError([], "x", { cause: e }); }; } }
export function f57() { try { a(); } catch (e) { try { y(); } catch (e) { throw new AggregateError([], "x", { cause: e }); } } }
export function f58() { try { a(); } catch (e) { { let e = 1; throw new AggregateError([], "x", { cause: e }); } } }
export function f59() { try { a(); } catch (e) { class Q { static { throw new AggregateError([], "x", { cause: e }); } } } }
export function f60() { try { a(); } catch (e) { throw new CustomError("x"); } }
export function f61() { try { a(); } catch (e) { const f = () => { throw new CustomError("x"); }; } }
export function f62() { try { a(); } catch (e) { try { y(); } catch (e) { throw new CustomError("x"); } } }
export function f63() { try { a(); } catch (e) { { let e = 1; throw new CustomError("x"); } } }
export function f64() { try { a(); } catch (e) { class Q { static { throw new CustomError("x"); } } } }
export function f65() { try { a(); } catch (e) { throw new Error(); } }
export function f66() { try { a(); } catch (e) { const f = () => { throw new Error(); }; } }
export function f67() { try { a(); } catch (e) { try { y(); } catch (e) { throw new Error(); } } }
export function f68() { try { a(); } catch (e) { { let e = 1; throw new Error(); } } }
export function f69() { try { a(); } catch (e) { class Q { static { throw new Error(); } } } }
export function f70() { try { a(); } catch (e) { throw new Error("x", opts); } }
export function f71() { try { a(); } catch (e) { const f = () => { throw new Error("x", opts); }; } }
export function f72() { try { a(); } catch (e) { try { y(); } catch (e) { throw new Error("x", opts); } } }
export function f73() { try { a(); } catch (e) { { let e = 1; throw new Error("x", opts); } } }
export function f74() { try { a(); } catch (e) { class Q { static { throw new Error("x", opts); } } } }
export function f75() { try { a(); } catch (e) { throw new Error("x", { ["cause"]: e }); } }
export function f76() { try { a(); } catch (e) { const f = () => { throw new Error("x", { ["cause"]: e }); }; } }
export function f77() { try { a(); } catch (e) { try { y(); } catch (e) { throw new Error("x", { ["cause"]: e }); } } }
export function f78() { try { a(); } catch (e) { { let e = 1; throw new Error("x", { ["cause"]: e }); } } }
export function f79() { try { a(); } catch (e) { class Q { static { throw new Error("x", { ["cause"]: e }); } } } }
export function f80() { try { a(); } catch (e) { throw new Error("x", { [k]: e }); } }
export function f81() { try { a(); } catch (e) { const f = () => { throw new Error("x", { [k]: e }); }; } }
export function f82() { try { a(); } catch (e) { try { y(); } catch (e) { throw new Error("x", { [k]: e }); } } }
export function f83() { try { a(); } catch (e) { { let e = 1; throw new Error("x", { [k]: e }); } } }
export function f84() { try { a(); } catch (e) { class Q { static { throw new Error("x", { [k]: e }); } } } }
export function f85() { try { a(); } catch (e) { throw new Error("x", { [`cause`]: e }); } }
export function f86() { try { a(); } catch (e) { const f = () => { throw new Error("x", { [`cause`]: e }); }; } }
export function f87() { try { a(); } catch (e) { try { y(); } catch (e) { throw new Error("x", { [`cause`]: e }); } } }
export function f88() { try { a(); } catch (e) { { let e = 1; throw new Error("x", { [`cause`]: e }); } } }
export function f89() { try { a(); } catch (e) { class Q { static { throw new Error("x", { [`cause`]: e }); } } } }
export function f90() { try { a(); } catch (e) { throw new Error("x", { cause: e as Error }); } }
export function f91() { try { a(); } catch (e) { const f = () => { throw new Error("x", { cause: e as Error }); }; } }
export function f92() { try { a(); } catch (e) { try { y(); } catch (e) { throw new Error("x", { cause: e as Error }); } } }
export function f93() { try { a(); } catch (e) { { let e = 1; throw new Error("x", { cause: e as Error }); } } }
export function f94() { try { a(); } catch (e) { class Q { static { throw new Error("x", { cause: e as Error }); } } } }
export function f95() { try { a(); } catch (e) { throw new Error("x", {}); } }
export function f96() { try { a(); } catch (e) { const f = () => { throw new Error("x", {}); }; } }
export function f97() { try { a(); } catch (e) { try { y(); } catch (e) { throw new Error("x", {}); } } }
export function f98() { try { a(); } catch (e) { { let e = 1; throw new Error("x", {}); } } }
export function f99() { try { a(); } catch (e) { class Q { static { throw new Error("x", {}); } } } }
export function f100() { try { a(); } catch (e) { throw new SuppressedError(e, f, "x"); } }
export function f101() { try { a(); } catch (e) { const f = () => { throw new SuppressedError(e, f, "x"); }; } }
export function f102() { try { a(); } catch (e) { try { y(); } catch (e) { throw new SuppressedError(e, f, "x"); } } }
export function f103() { try { a(); } catch (e) { { let e = 1; throw new SuppressedError(e, f, "x"); } } }
export function f104() { try { a(); } catch (e) { class Q { static { throw new SuppressedError(e, f, "x"); } } } }
export function f105() { try { a(); } catch (e) { throw new Error("x", { cause() {} }); } }
export function f106() { try { a(); } catch (e) { const f = () => { throw new Error("x", { cause() {} }); }; } }
export function f107() { try { a(); } catch (e) { try { y(); } catch (e) { throw new Error("x", { cause() {} }); } } }
export function f108() { try { a(); } catch (e) { { let e = 1; throw new Error("x", { cause() {} }); } } }
export function f109() { try { a(); } catch (e) { class Q { static { throw new Error("x", { cause() {} }); } } } }
export function f110() { try { a(); } catch (e) { throw new Error(...args); } }
export function f111() { try { a(); } catch (e) { const f = () => { throw new Error(...args); }; } }
export function f112() { try { a(); } catch (e) { try { y(); } catch (e) { throw new Error(...args); } } }
export function f113() { try { a(); } catch (e) { { let e = 1; throw new Error(...args); } } }
export function f114() { try { a(); } catch (e) { class Q { static { throw new Error(...args); } } } }
export function f115() { try { a(); } catch (e) { throw new Error("x", ...rest); } }
export function f116() { try { a(); } catch (e) { const f = () => { throw new Error("x", ...rest); }; } }
export function f117() { try { a(); } catch (e) { try { y(); } catch (e) { throw new Error("x", ...rest); } } }
export function f118() { try { a(); } catch (e) { { let e = 1; throw new Error("x", ...rest); } } }
export function f119() { try { a(); } catch (e) { class Q { static { throw new Error("x", ...rest); } } } }
export function f120() { try { a(); } catch (e) { throw new window.Error("x"); } }
export function f121() { try { a(); } catch (e) { const f = () => { throw new window.Error("x"); }; } }
export function f122() { try { a(); } catch (e) { try { y(); } catch (e) { throw new window.Error("x"); } } }
export function f123() { try { a(); } catch (e) { { let e = 1; throw new window.Error("x"); } } }
export function f124() { try { a(); } catch (e) { class Q { static { throw new window.Error("x"); } } } }
export function f125() { try { a(); } catch (e) { throw new Error("x", { cause: (e) }); } }
export function f126() { try { a(); } catch (e) { const f = () => { throw new Error("x", { cause: (e) }); }; } }
export function f127() { try { a(); } catch (e) { try { y(); } catch (e) { throw new Error("x", { cause: (e) }); } } }
export function f128() { try { a(); } catch (e) { { let e = 1; throw new Error("x", { cause: (e) }); } } }
export function f129() { try { a(); } catch (e) { class Q { static { throw new Error("x", { cause: (e) }); } } } }
export function f130() { try { a(); } catch (e) { throw new Error("x", { cause: e, cause: 1 }); } }
export function f131() { try { a(); } catch (e) { const f = () => { throw new Error("x", { cause: e, cause: 1 }); }; } }
export function f132() { try { a(); } catch (e) { try { y(); } catch (e) { throw new Error("x", { cause: e, cause: 1 }); } } }
export function f133() { try { a(); } catch (e) { { let e = 1; throw new Error("x", { cause: e, cause: 1 }); } } }
export function f134() { try { a(); } catch (e) { class Q { static { throw new Error("x", { cause: e, cause: 1 }); } } } }
export function f135() { try { a(); } catch ({ message }) { throw new Error("x"); } }
export function f136() { try { a(); } catch ({ message }) { const f = () => { throw new Error("x"); }; } }
export function f137() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new Error("x"); } } }
export function f138() { try { a(); } catch ({ message }) { { let e = 1; throw new Error("x"); } } }
export function f139() { try { a(); } catch ({ message }) { class Q { static { throw new Error("x"); } } } }
export function f140() { try { a(); } catch ({ message }) { throw new Error("x", { cause: e }); } }
export function f141() { try { a(); } catch ({ message }) { const f = () => { throw new Error("x", { cause: e }); }; } }
export function f142() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new Error("x", { cause: e }); } } }
export function f143() { try { a(); } catch ({ message }) { { let e = 1; throw new Error("x", { cause: e }); } } }
export function f144() { try { a(); } catch ({ message }) { class Q { static { throw new Error("x", { cause: e }); } } } }
export function f145() { try { a(); } catch ({ message }) { throw new Error("x", { cause: err }); } }
export function f146() { try { a(); } catch ({ message }) { const f = () => { throw new Error("x", { cause: err }); }; } }
export function f147() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new Error("x", { cause: err }); } } }
export function f148() { try { a(); } catch ({ message }) { { let e = 1; throw new Error("x", { cause: err }); } } }
export function f149() { try { a(); } catch ({ message }) { class Q { static { throw new Error("x", { cause: err }); } } } }
export function f150() { try { a(); } catch ({ message }) { throw new Error("x", { cause }); } }
export function f151() { try { a(); } catch ({ message }) { const f = () => { throw new Error("x", { cause }); }; } }
export function f152() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new Error("x", { cause }); } } }
export function f153() { try { a(); } catch ({ message }) { { let e = 1; throw new Error("x", { cause }); } } }
export function f154() { try { a(); } catch ({ message }) { class Q { static { throw new Error("x", { cause }); } } } }
export function f155() { try { a(); } catch ({ message }) { throw new Error("x", { cause: other }); } }
export function f156() { try { a(); } catch ({ message }) { const f = () => { throw new Error("x", { cause: other }); }; } }
export function f157() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new Error("x", { cause: other }); } } }
export function f158() { try { a(); } catch ({ message }) { { let e = 1; throw new Error("x", { cause: other }); } } }
export function f159() { try { a(); } catch ({ message }) { class Q { static { throw new Error("x", { cause: other }); } } } }
export function f160() { try { a(); } catch ({ message }) { throw new Error("x", { ...opts }); } }
export function f161() { try { a(); } catch ({ message }) { const f = () => { throw new Error("x", { ...opts }); }; } }
export function f162() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new Error("x", { ...opts }); } } }
export function f163() { try { a(); } catch ({ message }) { { let e = 1; throw new Error("x", { ...opts }); } } }
export function f164() { try { a(); } catch ({ message }) { class Q { static { throw new Error("x", { ...opts }); } } } }
export function f165() { try { a(); } catch ({ message }) { throw new Error("x", { ...opts, cause: e }); } }
export function f166() { try { a(); } catch ({ message }) { const f = () => { throw new Error("x", { ...opts, cause: e }); }; } }
export function f167() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new Error("x", { ...opts, cause: e }); } } }
export function f168() { try { a(); } catch ({ message }) { { let e = 1; throw new Error("x", { ...opts, cause: e }); } } }
export function f169() { try { a(); } catch ({ message }) { class Q { static { throw new Error("x", { ...opts, cause: e }); } } } }
export function f170() { try { a(); } catch ({ message }) { throw new Error("x", { cause: e, ...opts }); } }
export function f171() { try { a(); } catch ({ message }) { const f = () => { throw new Error("x", { cause: e, ...opts }); }; } }
export function f172() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new Error("x", { cause: e, ...opts }); } } }
export function f173() { try { a(); } catch ({ message }) { { let e = 1; throw new Error("x", { cause: e, ...opts }); } } }
export function f174() { try { a(); } catch ({ message }) { class Q { static { throw new Error("x", { cause: e, ...opts }); } } } }
export function f175() { try { a(); } catch ({ message }) { throw Error("x"); } }
export function f176() { try { a(); } catch ({ message }) { const f = () => { throw Error("x"); }; } }
export function f177() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw Error("x"); } } }
export function f178() { try { a(); } catch ({ message }) { { let e = 1; throw Error("x"); } } }
export function f179() { try { a(); } catch ({ message }) { class Q { static { throw Error("x"); } } } }
export function f180() { try { a(); } catch ({ message }) { throw new TypeError("x"); } }
export function f181() { try { a(); } catch ({ message }) { const f = () => { throw new TypeError("x"); }; } }
export function f182() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new TypeError("x"); } } }
export function f183() { try { a(); } catch ({ message }) { { let e = 1; throw new TypeError("x"); } } }
export function f184() { try { a(); } catch ({ message }) { class Q { static { throw new TypeError("x"); } } } }
export function f185() { try { a(); } catch ({ message }) { throw new AggregateError([], "x"); } }
export function f186() { try { a(); } catch ({ message }) { const f = () => { throw new AggregateError([], "x"); }; } }
export function f187() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new AggregateError([], "x"); } } }
export function f188() { try { a(); } catch ({ message }) { { let e = 1; throw new AggregateError([], "x"); } } }
export function f189() { try { a(); } catch ({ message }) { class Q { static { throw new AggregateError([], "x"); } } } }
export function f190() { try { a(); } catch ({ message }) { throw new AggregateError([], "x", { cause: e }); } }
export function f191() { try { a(); } catch ({ message }) { const f = () => { throw new AggregateError([], "x", { cause: e }); }; } }
export function f192() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new AggregateError([], "x", { cause: e }); } } }
export function f193() { try { a(); } catch ({ message }) { { let e = 1; throw new AggregateError([], "x", { cause: e }); } } }
export function f194() { try { a(); } catch ({ message }) { class Q { static { throw new AggregateError([], "x", { cause: e }); } } } }
export function f195() { try { a(); } catch ({ message }) { throw new CustomError("x"); } }
export function f196() { try { a(); } catch ({ message }) { const f = () => { throw new CustomError("x"); }; } }
export function f197() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new CustomError("x"); } } }
export function f198() { try { a(); } catch ({ message }) { { let e = 1; throw new CustomError("x"); } } }
export function f199() { try { a(); } catch ({ message }) { class Q { static { throw new CustomError("x"); } } } }
export function f200() { try { a(); } catch ({ message }) { throw new Error(); } }
export function f201() { try { a(); } catch ({ message }) { const f = () => { throw new Error(); }; } }
export function f202() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new Error(); } } }
export function f203() { try { a(); } catch ({ message }) { { let e = 1; throw new Error(); } } }
export function f204() { try { a(); } catch ({ message }) { class Q { static { throw new Error(); } } } }
export function f205() { try { a(); } catch ({ message }) { throw new Error("x", opts); } }
export function f206() { try { a(); } catch ({ message }) { const f = () => { throw new Error("x", opts); }; } }
export function f207() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new Error("x", opts); } } }
export function f208() { try { a(); } catch ({ message }) { { let e = 1; throw new Error("x", opts); } } }
export function f209() { try { a(); } catch ({ message }) { class Q { static { throw new Error("x", opts); } } } }
export function f210() { try { a(); } catch ({ message }) { throw new Error("x", { ["cause"]: e }); } }
export function f211() { try { a(); } catch ({ message }) { const f = () => { throw new Error("x", { ["cause"]: e }); }; } }
export function f212() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new Error("x", { ["cause"]: e }); } } }
export function f213() { try { a(); } catch ({ message }) { { let e = 1; throw new Error("x", { ["cause"]: e }); } } }
export function f214() { try { a(); } catch ({ message }) { class Q { static { throw new Error("x", { ["cause"]: e }); } } } }
export function f215() { try { a(); } catch ({ message }) { throw new Error("x", { [k]: e }); } }
export function f216() { try { a(); } catch ({ message }) { const f = () => { throw new Error("x", { [k]: e }); }; } }
export function f217() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new Error("x", { [k]: e }); } } }
export function f218() { try { a(); } catch ({ message }) { { let e = 1; throw new Error("x", { [k]: e }); } } }
export function f219() { try { a(); } catch ({ message }) { class Q { static { throw new Error("x", { [k]: e }); } } } }
export function f220() { try { a(); } catch ({ message }) { throw new Error("x", { [`cause`]: e }); } }
export function f221() { try { a(); } catch ({ message }) { const f = () => { throw new Error("x", { [`cause`]: e }); }; } }
export function f222() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new Error("x", { [`cause`]: e }); } } }
export function f223() { try { a(); } catch ({ message }) { { let e = 1; throw new Error("x", { [`cause`]: e }); } } }
export function f224() { try { a(); } catch ({ message }) { class Q { static { throw new Error("x", { [`cause`]: e }); } } } }
export function f225() { try { a(); } catch ({ message }) { throw new Error("x", { cause: e as Error }); } }
export function f226() { try { a(); } catch ({ message }) { const f = () => { throw new Error("x", { cause: e as Error }); }; } }
export function f227() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new Error("x", { cause: e as Error }); } } }
export function f228() { try { a(); } catch ({ message }) { { let e = 1; throw new Error("x", { cause: e as Error }); } } }
export function f229() { try { a(); } catch ({ message }) { class Q { static { throw new Error("x", { cause: e as Error }); } } } }
export function f230() { try { a(); } catch ({ message }) { throw new Error("x", {}); } }
export function f231() { try { a(); } catch ({ message }) { const f = () => { throw new Error("x", {}); }; } }
export function f232() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new Error("x", {}); } } }
export function f233() { try { a(); } catch ({ message }) { { let e = 1; throw new Error("x", {}); } } }
export function f234() { try { a(); } catch ({ message }) { class Q { static { throw new Error("x", {}); } } } }
export function f235() { try { a(); } catch ({ message }) { throw new SuppressedError(e, f, "x"); } }
export function f236() { try { a(); } catch ({ message }) { const f = () => { throw new SuppressedError(e, f, "x"); }; } }
export function f237() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new SuppressedError(e, f, "x"); } } }
export function f238() { try { a(); } catch ({ message }) { { let e = 1; throw new SuppressedError(e, f, "x"); } } }
export function f239() { try { a(); } catch ({ message }) { class Q { static { throw new SuppressedError(e, f, "x"); } } } }
export function f240() { try { a(); } catch ({ message }) { throw new Error("x", { cause() {} }); } }
export function f241() { try { a(); } catch ({ message }) { const f = () => { throw new Error("x", { cause() {} }); }; } }
export function f242() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new Error("x", { cause() {} }); } } }
export function f243() { try { a(); } catch ({ message }) { { let e = 1; throw new Error("x", { cause() {} }); } } }
export function f244() { try { a(); } catch ({ message }) { class Q { static { throw new Error("x", { cause() {} }); } } } }
export function f245() { try { a(); } catch ({ message }) { throw new Error(...args); } }
export function f246() { try { a(); } catch ({ message }) { const f = () => { throw new Error(...args); }; } }
export function f247() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new Error(...args); } } }
export function f248() { try { a(); } catch ({ message }) { { let e = 1; throw new Error(...args); } } }
export function f249() { try { a(); } catch ({ message }) { class Q { static { throw new Error(...args); } } } }
export function f250() { try { a(); } catch ({ message }) { throw new Error("x", ...rest); } }
export function f251() { try { a(); } catch ({ message }) { const f = () => { throw new Error("x", ...rest); }; } }
export function f252() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new Error("x", ...rest); } } }
export function f253() { try { a(); } catch ({ message }) { { let e = 1; throw new Error("x", ...rest); } } }
export function f254() { try { a(); } catch ({ message }) { class Q { static { throw new Error("x", ...rest); } } } }
export function f255() { try { a(); } catch ({ message }) { throw new window.Error("x"); } }
export function f256() { try { a(); } catch ({ message }) { const f = () => { throw new window.Error("x"); }; } }
export function f257() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new window.Error("x"); } } }
export function f258() { try { a(); } catch ({ message }) { { let e = 1; throw new window.Error("x"); } } }
export function f259() { try { a(); } catch ({ message }) { class Q { static { throw new window.Error("x"); } } } }
export function f260() { try { a(); } catch ({ message }) { throw new Error("x", { cause: (e) }); } }
export function f261() { try { a(); } catch ({ message }) { const f = () => { throw new Error("x", { cause: (e) }); }; } }
export function f262() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new Error("x", { cause: (e) }); } } }
export function f263() { try { a(); } catch ({ message }) { { let e = 1; throw new Error("x", { cause: (e) }); } } }
export function f264() { try { a(); } catch ({ message }) { class Q { static { throw new Error("x", { cause: (e) }); } } } }
export function f265() { try { a(); } catch ({ message }) { throw new Error("x", { cause: e, cause: 1 }); } }
export function f266() { try { a(); } catch ({ message }) { const f = () => { throw new Error("x", { cause: e, cause: 1 }); }; } }
export function f267() { try { a(); } catch ({ message }) { try { y(); } catch (e) { throw new Error("x", { cause: e, cause: 1 }); } } }
export function f268() { try { a(); } catch ({ message }) { { let e = 1; throw new Error("x", { cause: e, cause: 1 }); } } }
export function f269() { try { a(); } catch ({ message }) { class Q { static { throw new Error("x", { cause: e, cause: 1 }); } } } }
export function f270() { try { a(); } catch  { throw new Error("x"); } }
export function f271() { try { a(); } catch  { const f = () => { throw new Error("x"); }; } }
export function f272() { try { a(); } catch  { try { y(); } catch (e) { throw new Error("x"); } } }
export function f273() { try { a(); } catch  { { let e = 1; throw new Error("x"); } } }
export function f274() { try { a(); } catch  { class Q { static { throw new Error("x"); } } } }
export function f275() { try { a(); } catch  { throw new Error("x", { cause: e }); } }
export function f276() { try { a(); } catch  { const f = () => { throw new Error("x", { cause: e }); }; } }
export function f277() { try { a(); } catch  { try { y(); } catch (e) { throw new Error("x", { cause: e }); } } }
export function f278() { try { a(); } catch  { { let e = 1; throw new Error("x", { cause: e }); } } }
export function f279() { try { a(); } catch  { class Q { static { throw new Error("x", { cause: e }); } } } }
export function f280() { try { a(); } catch  { throw new Error("x", { cause: err }); } }
export function f281() { try { a(); } catch  { const f = () => { throw new Error("x", { cause: err }); }; } }
export function f282() { try { a(); } catch  { try { y(); } catch (e) { throw new Error("x", { cause: err }); } } }
export function f283() { try { a(); } catch  { { let e = 1; throw new Error("x", { cause: err }); } } }
export function f284() { try { a(); } catch  { class Q { static { throw new Error("x", { cause: err }); } } } }
export function f285() { try { a(); } catch  { throw new Error("x", { cause }); } }
export function f286() { try { a(); } catch  { const f = () => { throw new Error("x", { cause }); }; } }
export function f287() { try { a(); } catch  { try { y(); } catch (e) { throw new Error("x", { cause }); } } }
export function f288() { try { a(); } catch  { { let e = 1; throw new Error("x", { cause }); } } }
export function f289() { try { a(); } catch  { class Q { static { throw new Error("x", { cause }); } } } }
export function f290() { try { a(); } catch  { throw new Error("x", { cause: other }); } }
export function f291() { try { a(); } catch  { const f = () => { throw new Error("x", { cause: other }); }; } }
export function f292() { try { a(); } catch  { try { y(); } catch (e) { throw new Error("x", { cause: other }); } } }
export function f293() { try { a(); } catch  { { let e = 1; throw new Error("x", { cause: other }); } } }
export function f294() { try { a(); } catch  { class Q { static { throw new Error("x", { cause: other }); } } } }
export function f295() { try { a(); } catch  { throw new Error("x", { ...opts }); } }
export function f296() { try { a(); } catch  { const f = () => { throw new Error("x", { ...opts }); }; } }
export function f297() { try { a(); } catch  { try { y(); } catch (e) { throw new Error("x", { ...opts }); } } }
export function f298() { try { a(); } catch  { { let e = 1; throw new Error("x", { ...opts }); } } }
export function f299() { try { a(); } catch  { class Q { static { throw new Error("x", { ...opts }); } } } }
export function f300() { try { a(); } catch  { throw new Error("x", { ...opts, cause: e }); } }
export function f301() { try { a(); } catch  { const f = () => { throw new Error("x", { ...opts, cause: e }); }; } }
export function f302() { try { a(); } catch  { try { y(); } catch (e) { throw new Error("x", { ...opts, cause: e }); } } }
export function f303() { try { a(); } catch  { { let e = 1; throw new Error("x", { ...opts, cause: e }); } } }
export function f304() { try { a(); } catch  { class Q { static { throw new Error("x", { ...opts, cause: e }); } } } }
export function f305() { try { a(); } catch  { throw new Error("x", { cause: e, ...opts }); } }
export function f306() { try { a(); } catch  { const f = () => { throw new Error("x", { cause: e, ...opts }); }; } }
export function f307() { try { a(); } catch  { try { y(); } catch (e) { throw new Error("x", { cause: e, ...opts }); } } }
export function f308() { try { a(); } catch  { { let e = 1; throw new Error("x", { cause: e, ...opts }); } } }
export function f309() { try { a(); } catch  { class Q { static { throw new Error("x", { cause: e, ...opts }); } } } }
export function f310() { try { a(); } catch  { throw Error("x"); } }
export function f311() { try { a(); } catch  { const f = () => { throw Error("x"); }; } }
export function f312() { try { a(); } catch  { try { y(); } catch (e) { throw Error("x"); } } }
export function f313() { try { a(); } catch  { { let e = 1; throw Error("x"); } } }
export function f314() { try { a(); } catch  { class Q { static { throw Error("x"); } } } }
export function f315() { try { a(); } catch  { throw new TypeError("x"); } }
export function f316() { try { a(); } catch  { const f = () => { throw new TypeError("x"); }; } }
export function f317() { try { a(); } catch  { try { y(); } catch (e) { throw new TypeError("x"); } } }
export function f318() { try { a(); } catch  { { let e = 1; throw new TypeError("x"); } } }
export function f319() { try { a(); } catch  { class Q { static { throw new TypeError("x"); } } } }
export function f320() { try { a(); } catch  { throw new AggregateError([], "x"); } }
export function f321() { try { a(); } catch  { const f = () => { throw new AggregateError([], "x"); }; } }
export function f322() { try { a(); } catch  { try { y(); } catch (e) { throw new AggregateError([], "x"); } } }
export function f323() { try { a(); } catch  { { let e = 1; throw new AggregateError([], "x"); } } }
export function f324() { try { a(); } catch  { class Q { static { throw new AggregateError([], "x"); } } } }
export function f325() { try { a(); } catch  { throw new AggregateError([], "x", { cause: e }); } }
export function f326() { try { a(); } catch  { const f = () => { throw new AggregateError([], "x", { cause: e }); }; } }
export function f327() { try { a(); } catch  { try { y(); } catch (e) { throw new AggregateError([], "x", { cause: e }); } } }
export function f328() { try { a(); } catch  { { let e = 1; throw new AggregateError([], "x", { cause: e }); } } }
export function f329() { try { a(); } catch  { class Q { static { throw new AggregateError([], "x", { cause: e }); } } } }
export function f330() { try { a(); } catch  { throw new CustomError("x"); } }
export function f331() { try { a(); } catch  { const f = () => { throw new CustomError("x"); }; } }
export function f332() { try { a(); } catch  { try { y(); } catch (e) { throw new CustomError("x"); } } }
export function f333() { try { a(); } catch  { { let e = 1; throw new CustomError("x"); } } }
export function f334() { try { a(); } catch  { class Q { static { throw new CustomError("x"); } } } }
export function f335() { try { a(); } catch  { throw new Error(); } }
export function f336() { try { a(); } catch  { const f = () => { throw new Error(); }; } }
export function f337() { try { a(); } catch  { try { y(); } catch (e) { throw new Error(); } } }
export function f338() { try { a(); } catch  { { let e = 1; throw new Error(); } } }
export function f339() { try { a(); } catch  { class Q { static { throw new Error(); } } } }
export function f340() { try { a(); } catch  { throw new Error("x", opts); } }
export function f341() { try { a(); } catch  { const f = () => { throw new Error("x", opts); }; } }
export function f342() { try { a(); } catch  { try { y(); } catch (e) { throw new Error("x", opts); } } }
export function f343() { try { a(); } catch  { { let e = 1; throw new Error("x", opts); } } }
export function f344() { try { a(); } catch  { class Q { static { throw new Error("x", opts); } } } }
export function f345() { try { a(); } catch  { throw new Error("x", { ["cause"]: e }); } }
export function f346() { try { a(); } catch  { const f = () => { throw new Error("x", { ["cause"]: e }); }; } }
export function f347() { try { a(); } catch  { try { y(); } catch (e) { throw new Error("x", { ["cause"]: e }); } } }
export function f348() { try { a(); } catch  { { let e = 1; throw new Error("x", { ["cause"]: e }); } } }
export function f349() { try { a(); } catch  { class Q { static { throw new Error("x", { ["cause"]: e }); } } } }
export function f350() { try { a(); } catch  { throw new Error("x", { [k]: e }); } }
export function f351() { try { a(); } catch  { const f = () => { throw new Error("x", { [k]: e }); }; } }
export function f352() { try { a(); } catch  { try { y(); } catch (e) { throw new Error("x", { [k]: e }); } } }
export function f353() { try { a(); } catch  { { let e = 1; throw new Error("x", { [k]: e }); } } }
export function f354() { try { a(); } catch  { class Q { static { throw new Error("x", { [k]: e }); } } } }
export function f355() { try { a(); } catch  { throw new Error("x", { [`cause`]: e }); } }
export function f356() { try { a(); } catch  { const f = () => { throw new Error("x", { [`cause`]: e }); }; } }
export function f357() { try { a(); } catch  { try { y(); } catch (e) { throw new Error("x", { [`cause`]: e }); } } }
export function f358() { try { a(); } catch  { { let e = 1; throw new Error("x", { [`cause`]: e }); } } }
export function f359() { try { a(); } catch  { class Q { static { throw new Error("x", { [`cause`]: e }); } } } }
export function f360() { try { a(); } catch  { throw new Error("x", { cause: e as Error }); } }
export function f361() { try { a(); } catch  { const f = () => { throw new Error("x", { cause: e as Error }); }; } }
export function f362() { try { a(); } catch  { try { y(); } catch (e) { throw new Error("x", { cause: e as Error }); } } }
export function f363() { try { a(); } catch  { { let e = 1; throw new Error("x", { cause: e as Error }); } } }
export function f364() { try { a(); } catch  { class Q { static { throw new Error("x", { cause: e as Error }); } } } }
export function f365() { try { a(); } catch  { throw new Error("x", {}); } }
export function f366() { try { a(); } catch  { const f = () => { throw new Error("x", {}); }; } }
export function f367() { try { a(); } catch  { try { y(); } catch (e) { throw new Error("x", {}); } } }
export function f368() { try { a(); } catch  { { let e = 1; throw new Error("x", {}); } } }
export function f369() { try { a(); } catch  { class Q { static { throw new Error("x", {}); } } } }
export function f370() { try { a(); } catch  { throw new SuppressedError(e, f, "x"); } }
export function f371() { try { a(); } catch  { const f = () => { throw new SuppressedError(e, f, "x"); }; } }
export function f372() { try { a(); } catch  { try { y(); } catch (e) { throw new SuppressedError(e, f, "x"); } } }
export function f373() { try { a(); } catch  { { let e = 1; throw new SuppressedError(e, f, "x"); } } }
export function f374() { try { a(); } catch  { class Q { static { throw new SuppressedError(e, f, "x"); } } } }
export function f375() { try { a(); } catch  { throw new Error("x", { cause() {} }); } }
export function f376() { try { a(); } catch  { const f = () => { throw new Error("x", { cause() {} }); }; } }
export function f377() { try { a(); } catch  { try { y(); } catch (e) { throw new Error("x", { cause() {} }); } } }
export function f378() { try { a(); } catch  { { let e = 1; throw new Error("x", { cause() {} }); } } }
export function f379() { try { a(); } catch  { class Q { static { throw new Error("x", { cause() {} }); } } } }
export function f380() { try { a(); } catch  { throw new Error(...args); } }
export function f381() { try { a(); } catch  { const f = () => { throw new Error(...args); }; } }
export function f382() { try { a(); } catch  { try { y(); } catch (e) { throw new Error(...args); } } }
export function f383() { try { a(); } catch  { { let e = 1; throw new Error(...args); } } }
export function f384() { try { a(); } catch  { class Q { static { throw new Error(...args); } } } }
export function f385() { try { a(); } catch  { throw new Error("x", ...rest); } }
export function f386() { try { a(); } catch  { const f = () => { throw new Error("x", ...rest); }; } }
export function f387() { try { a(); } catch  { try { y(); } catch (e) { throw new Error("x", ...rest); } } }
export function f388() { try { a(); } catch  { { let e = 1; throw new Error("x", ...rest); } } }
export function f389() { try { a(); } catch  { class Q { static { throw new Error("x", ...rest); } } } }
export function f390() { try { a(); } catch  { throw new window.Error("x"); } }
export function f391() { try { a(); } catch  { const f = () => { throw new window.Error("x"); }; } }
export function f392() { try { a(); } catch  { try { y(); } catch (e) { throw new window.Error("x"); } } }
export function f393() { try { a(); } catch  { { let e = 1; throw new window.Error("x"); } } }
export function f394() { try { a(); } catch  { class Q { static { throw new window.Error("x"); } } } }
export function f395() { try { a(); } catch  { throw new Error("x", { cause: (e) }); } }
export function f396() { try { a(); } catch  { const f = () => { throw new Error("x", { cause: (e) }); }; } }
export function f397() { try { a(); } catch  { try { y(); } catch (e) { throw new Error("x", { cause: (e) }); } } }
export function f398() { try { a(); } catch  { { let e = 1; throw new Error("x", { cause: (e) }); } } }
export function f399() { try { a(); } catch  { class Q { static { throw new Error("x", { cause: (e) }); } } } }
export function f400() { try { a(); } catch  { throw new Error("x", { cause: e, cause: 1 }); } }
export function f401() { try { a(); } catch  { const f = () => { throw new Error("x", { cause: e, cause: 1 }); }; } }
export function f402() { try { a(); } catch  { try { y(); } catch (e) { throw new Error("x", { cause: e, cause: 1 }); } } }
export function f403() { try { a(); } catch  { { let e = 1; throw new Error("x", { cause: e, cause: 1 }); } } }
export function f404() { try { a(); } catch  { class Q { static { throw new Error("x", { cause: e, cause: 1 }); } } } }
export function f405() { try { a(); } catch (err: unknown) { throw new Error("x"); } }
export function f406() { try { a(); } catch (err: unknown) { const f = () => { throw new Error("x"); }; } }
export function f407() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new Error("x"); } } }
export function f408() { try { a(); } catch (err: unknown) { { let e = 1; throw new Error("x"); } } }
export function f409() { try { a(); } catch (err: unknown) { class Q { static { throw new Error("x"); } } } }
export function f410() { try { a(); } catch (err: unknown) { throw new Error("x", { cause: e }); } }
export function f411() { try { a(); } catch (err: unknown) { const f = () => { throw new Error("x", { cause: e }); }; } }
export function f412() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new Error("x", { cause: e }); } } }
export function f413() { try { a(); } catch (err: unknown) { { let e = 1; throw new Error("x", { cause: e }); } } }
export function f414() { try { a(); } catch (err: unknown) { class Q { static { throw new Error("x", { cause: e }); } } } }
export function f415() { try { a(); } catch (err: unknown) { throw new Error("x", { cause: err }); } }
export function f416() { try { a(); } catch (err: unknown) { const f = () => { throw new Error("x", { cause: err }); }; } }
export function f417() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new Error("x", { cause: err }); } } }
export function f418() { try { a(); } catch (err: unknown) { { let e = 1; throw new Error("x", { cause: err }); } } }
export function f419() { try { a(); } catch (err: unknown) { class Q { static { throw new Error("x", { cause: err }); } } } }
export function f420() { try { a(); } catch (err: unknown) { throw new Error("x", { cause }); } }
export function f421() { try { a(); } catch (err: unknown) { const f = () => { throw new Error("x", { cause }); }; } }
export function f422() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new Error("x", { cause }); } } }
export function f423() { try { a(); } catch (err: unknown) { { let e = 1; throw new Error("x", { cause }); } } }
export function f424() { try { a(); } catch (err: unknown) { class Q { static { throw new Error("x", { cause }); } } } }
export function f425() { try { a(); } catch (err: unknown) { throw new Error("x", { cause: other }); } }
export function f426() { try { a(); } catch (err: unknown) { const f = () => { throw new Error("x", { cause: other }); }; } }
export function f427() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new Error("x", { cause: other }); } } }
export function f428() { try { a(); } catch (err: unknown) { { let e = 1; throw new Error("x", { cause: other }); } } }
export function f429() { try { a(); } catch (err: unknown) { class Q { static { throw new Error("x", { cause: other }); } } } }
export function f430() { try { a(); } catch (err: unknown) { throw new Error("x", { ...opts }); } }
export function f431() { try { a(); } catch (err: unknown) { const f = () => { throw new Error("x", { ...opts }); }; } }
export function f432() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new Error("x", { ...opts }); } } }
export function f433() { try { a(); } catch (err: unknown) { { let e = 1; throw new Error("x", { ...opts }); } } }
export function f434() { try { a(); } catch (err: unknown) { class Q { static { throw new Error("x", { ...opts }); } } } }
export function f435() { try { a(); } catch (err: unknown) { throw new Error("x", { ...opts, cause: e }); } }
export function f436() { try { a(); } catch (err: unknown) { const f = () => { throw new Error("x", { ...opts, cause: e }); }; } }
export function f437() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new Error("x", { ...opts, cause: e }); } } }
export function f438() { try { a(); } catch (err: unknown) { { let e = 1; throw new Error("x", { ...opts, cause: e }); } } }
export function f439() { try { a(); } catch (err: unknown) { class Q { static { throw new Error("x", { ...opts, cause: e }); } } } }
export function f440() { try { a(); } catch (err: unknown) { throw new Error("x", { cause: e, ...opts }); } }
export function f441() { try { a(); } catch (err: unknown) { const f = () => { throw new Error("x", { cause: e, ...opts }); }; } }
export function f442() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new Error("x", { cause: e, ...opts }); } } }
export function f443() { try { a(); } catch (err: unknown) { { let e = 1; throw new Error("x", { cause: e, ...opts }); } } }
export function f444() { try { a(); } catch (err: unknown) { class Q { static { throw new Error("x", { cause: e, ...opts }); } } } }
export function f445() { try { a(); } catch (err: unknown) { throw Error("x"); } }
export function f446() { try { a(); } catch (err: unknown) { const f = () => { throw Error("x"); }; } }
export function f447() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw Error("x"); } } }
export function f448() { try { a(); } catch (err: unknown) { { let e = 1; throw Error("x"); } } }
export function f449() { try { a(); } catch (err: unknown) { class Q { static { throw Error("x"); } } } }
export function f450() { try { a(); } catch (err: unknown) { throw new TypeError("x"); } }
export function f451() { try { a(); } catch (err: unknown) { const f = () => { throw new TypeError("x"); }; } }
export function f452() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new TypeError("x"); } } }
export function f453() { try { a(); } catch (err: unknown) { { let e = 1; throw new TypeError("x"); } } }
export function f454() { try { a(); } catch (err: unknown) { class Q { static { throw new TypeError("x"); } } } }
export function f455() { try { a(); } catch (err: unknown) { throw new AggregateError([], "x"); } }
export function f456() { try { a(); } catch (err: unknown) { const f = () => { throw new AggregateError([], "x"); }; } }
export function f457() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new AggregateError([], "x"); } } }
export function f458() { try { a(); } catch (err: unknown) { { let e = 1; throw new AggregateError([], "x"); } } }
export function f459() { try { a(); } catch (err: unknown) { class Q { static { throw new AggregateError([], "x"); } } } }
export function f460() { try { a(); } catch (err: unknown) { throw new AggregateError([], "x", { cause: e }); } }
export function f461() { try { a(); } catch (err: unknown) { const f = () => { throw new AggregateError([], "x", { cause: e }); }; } }
export function f462() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new AggregateError([], "x", { cause: e }); } } }
export function f463() { try { a(); } catch (err: unknown) { { let e = 1; throw new AggregateError([], "x", { cause: e }); } } }
export function f464() { try { a(); } catch (err: unknown) { class Q { static { throw new AggregateError([], "x", { cause: e }); } } } }
export function f465() { try { a(); } catch (err: unknown) { throw new CustomError("x"); } }
export function f466() { try { a(); } catch (err: unknown) { const f = () => { throw new CustomError("x"); }; } }
export function f467() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new CustomError("x"); } } }
export function f468() { try { a(); } catch (err: unknown) { { let e = 1; throw new CustomError("x"); } } }
export function f469() { try { a(); } catch (err: unknown) { class Q { static { throw new CustomError("x"); } } } }
export function f470() { try { a(); } catch (err: unknown) { throw new Error(); } }
export function f471() { try { a(); } catch (err: unknown) { const f = () => { throw new Error(); }; } }
export function f472() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new Error(); } } }
export function f473() { try { a(); } catch (err: unknown) { { let e = 1; throw new Error(); } } }
export function f474() { try { a(); } catch (err: unknown) { class Q { static { throw new Error(); } } } }
export function f475() { try { a(); } catch (err: unknown) { throw new Error("x", opts); } }
export function f476() { try { a(); } catch (err: unknown) { const f = () => { throw new Error("x", opts); }; } }
export function f477() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new Error("x", opts); } } }
export function f478() { try { a(); } catch (err: unknown) { { let e = 1; throw new Error("x", opts); } } }
export function f479() { try { a(); } catch (err: unknown) { class Q { static { throw new Error("x", opts); } } } }
export function f480() { try { a(); } catch (err: unknown) { throw new Error("x", { ["cause"]: e }); } }
export function f481() { try { a(); } catch (err: unknown) { const f = () => { throw new Error("x", { ["cause"]: e }); }; } }
export function f482() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new Error("x", { ["cause"]: e }); } } }
export function f483() { try { a(); } catch (err: unknown) { { let e = 1; throw new Error("x", { ["cause"]: e }); } } }
export function f484() { try { a(); } catch (err: unknown) { class Q { static { throw new Error("x", { ["cause"]: e }); } } } }
export function f485() { try { a(); } catch (err: unknown) { throw new Error("x", { [k]: e }); } }
export function f486() { try { a(); } catch (err: unknown) { const f = () => { throw new Error("x", { [k]: e }); }; } }
export function f487() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new Error("x", { [k]: e }); } } }
export function f488() { try { a(); } catch (err: unknown) { { let e = 1; throw new Error("x", { [k]: e }); } } }
export function f489() { try { a(); } catch (err: unknown) { class Q { static { throw new Error("x", { [k]: e }); } } } }
export function f490() { try { a(); } catch (err: unknown) { throw new Error("x", { [`cause`]: e }); } }
export function f491() { try { a(); } catch (err: unknown) { const f = () => { throw new Error("x", { [`cause`]: e }); }; } }
export function f492() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new Error("x", { [`cause`]: e }); } } }
export function f493() { try { a(); } catch (err: unknown) { { let e = 1; throw new Error("x", { [`cause`]: e }); } } }
export function f494() { try { a(); } catch (err: unknown) { class Q { static { throw new Error("x", { [`cause`]: e }); } } } }
export function f495() { try { a(); } catch (err: unknown) { throw new Error("x", { cause: e as Error }); } }
export function f496() { try { a(); } catch (err: unknown) { const f = () => { throw new Error("x", { cause: e as Error }); }; } }
export function f497() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new Error("x", { cause: e as Error }); } } }
export function f498() { try { a(); } catch (err: unknown) { { let e = 1; throw new Error("x", { cause: e as Error }); } } }
export function f499() { try { a(); } catch (err: unknown) { class Q { static { throw new Error("x", { cause: e as Error }); } } } }
export function f500() { try { a(); } catch (err: unknown) { throw new Error("x", {}); } }
export function f501() { try { a(); } catch (err: unknown) { const f = () => { throw new Error("x", {}); }; } }
export function f502() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new Error("x", {}); } } }
export function f503() { try { a(); } catch (err: unknown) { { let e = 1; throw new Error("x", {}); } } }
export function f504() { try { a(); } catch (err: unknown) { class Q { static { throw new Error("x", {}); } } } }
export function f505() { try { a(); } catch (err: unknown) { throw new SuppressedError(e, f, "x"); } }
export function f506() { try { a(); } catch (err: unknown) { const f = () => { throw new SuppressedError(e, f, "x"); }; } }
export function f507() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new SuppressedError(e, f, "x"); } } }
export function f508() { try { a(); } catch (err: unknown) { { let e = 1; throw new SuppressedError(e, f, "x"); } } }
export function f509() { try { a(); } catch (err: unknown) { class Q { static { throw new SuppressedError(e, f, "x"); } } } }
export function f510() { try { a(); } catch (err: unknown) { throw new Error("x", { cause() {} }); } }
export function f511() { try { a(); } catch (err: unknown) { const f = () => { throw new Error("x", { cause() {} }); }; } }
export function f512() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new Error("x", { cause() {} }); } } }
export function f513() { try { a(); } catch (err: unknown) { { let e = 1; throw new Error("x", { cause() {} }); } } }
export function f514() { try { a(); } catch (err: unknown) { class Q { static { throw new Error("x", { cause() {} }); } } } }
export function f515() { try { a(); } catch (err: unknown) { throw new Error(...args); } }
export function f516() { try { a(); } catch (err: unknown) { const f = () => { throw new Error(...args); }; } }
export function f517() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new Error(...args); } } }
export function f518() { try { a(); } catch (err: unknown) { { let e = 1; throw new Error(...args); } } }
export function f519() { try { a(); } catch (err: unknown) { class Q { static { throw new Error(...args); } } } }
export function f520() { try { a(); } catch (err: unknown) { throw new Error("x", ...rest); } }
export function f521() { try { a(); } catch (err: unknown) { const f = () => { throw new Error("x", ...rest); }; } }
export function f522() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new Error("x", ...rest); } } }
export function f523() { try { a(); } catch (err: unknown) { { let e = 1; throw new Error("x", ...rest); } } }
export function f524() { try { a(); } catch (err: unknown) { class Q { static { throw new Error("x", ...rest); } } } }
export function f525() { try { a(); } catch (err: unknown) { throw new window.Error("x"); } }
export function f526() { try { a(); } catch (err: unknown) { const f = () => { throw new window.Error("x"); }; } }
export function f527() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new window.Error("x"); } } }
export function f528() { try { a(); } catch (err: unknown) { { let e = 1; throw new window.Error("x"); } } }
export function f529() { try { a(); } catch (err: unknown) { class Q { static { throw new window.Error("x"); } } } }
export function f530() { try { a(); } catch (err: unknown) { throw new Error("x", { cause: (e) }); } }
export function f531() { try { a(); } catch (err: unknown) { const f = () => { throw new Error("x", { cause: (e) }); }; } }
export function f532() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new Error("x", { cause: (e) }); } } }
export function f533() { try { a(); } catch (err: unknown) { { let e = 1; throw new Error("x", { cause: (e) }); } } }
export function f534() { try { a(); } catch (err: unknown) { class Q { static { throw new Error("x", { cause: (e) }); } } } }
export function f535() { try { a(); } catch (err: unknown) { throw new Error("x", { cause: e, cause: 1 }); } }
export function f536() { try { a(); } catch (err: unknown) { const f = () => { throw new Error("x", { cause: e, cause: 1 }); }; } }
export function f537() { try { a(); } catch (err: unknown) { try { y(); } catch (e) { throw new Error("x", { cause: e, cause: 1 }); } } }
export function f538() { try { a(); } catch (err: unknown) { { let e = 1; throw new Error("x", { cause: e, cause: 1 }); } } }
export function f539() { try { a(); } catch (err: unknown) { class Q { static { throw new Error("x", { cause: e, cause: 1 }); } } } }
export function f540() { try { a(); } catch (cause) { throw new Error("x"); } }
export function f541() { try { a(); } catch (cause) { const f = () => { throw new Error("x"); }; } }
export function f542() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new Error("x"); } } }
export function f543() { try { a(); } catch (cause) { { let e = 1; throw new Error("x"); } } }
export function f544() { try { a(); } catch (cause) { class Q { static { throw new Error("x"); } } } }
export function f545() { try { a(); } catch (cause) { throw new Error("x", { cause: e }); } }
export function f546() { try { a(); } catch (cause) { const f = () => { throw new Error("x", { cause: e }); }; } }
export function f547() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new Error("x", { cause: e }); } } }
export function f548() { try { a(); } catch (cause) { { let e = 1; throw new Error("x", { cause: e }); } } }
export function f549() { try { a(); } catch (cause) { class Q { static { throw new Error("x", { cause: e }); } } } }
export function f550() { try { a(); } catch (cause) { throw new Error("x", { cause: err }); } }
export function f551() { try { a(); } catch (cause) { const f = () => { throw new Error("x", { cause: err }); }; } }
export function f552() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new Error("x", { cause: err }); } } }
export function f553() { try { a(); } catch (cause) { { let e = 1; throw new Error("x", { cause: err }); } } }
export function f554() { try { a(); } catch (cause) { class Q { static { throw new Error("x", { cause: err }); } } } }
export function f555() { try { a(); } catch (cause) { throw new Error("x", { cause }); } }
export function f556() { try { a(); } catch (cause) { const f = () => { throw new Error("x", { cause }); }; } }
export function f557() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new Error("x", { cause }); } } }
export function f558() { try { a(); } catch (cause) { { let e = 1; throw new Error("x", { cause }); } } }
export function f559() { try { a(); } catch (cause) { class Q { static { throw new Error("x", { cause }); } } } }
export function f560() { try { a(); } catch (cause) { throw new Error("x", { cause: other }); } }
export function f561() { try { a(); } catch (cause) { const f = () => { throw new Error("x", { cause: other }); }; } }
export function f562() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new Error("x", { cause: other }); } } }
export function f563() { try { a(); } catch (cause) { { let e = 1; throw new Error("x", { cause: other }); } } }
export function f564() { try { a(); } catch (cause) { class Q { static { throw new Error("x", { cause: other }); } } } }
export function f565() { try { a(); } catch (cause) { throw new Error("x", { ...opts }); } }
export function f566() { try { a(); } catch (cause) { const f = () => { throw new Error("x", { ...opts }); }; } }
export function f567() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new Error("x", { ...opts }); } } }
export function f568() { try { a(); } catch (cause) { { let e = 1; throw new Error("x", { ...opts }); } } }
export function f569() { try { a(); } catch (cause) { class Q { static { throw new Error("x", { ...opts }); } } } }
export function f570() { try { a(); } catch (cause) { throw new Error("x", { ...opts, cause: e }); } }
export function f571() { try { a(); } catch (cause) { const f = () => { throw new Error("x", { ...opts, cause: e }); }; } }
export function f572() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new Error("x", { ...opts, cause: e }); } } }
export function f573() { try { a(); } catch (cause) { { let e = 1; throw new Error("x", { ...opts, cause: e }); } } }
export function f574() { try { a(); } catch (cause) { class Q { static { throw new Error("x", { ...opts, cause: e }); } } } }
export function f575() { try { a(); } catch (cause) { throw new Error("x", { cause: e, ...opts }); } }
export function f576() { try { a(); } catch (cause) { const f = () => { throw new Error("x", { cause: e, ...opts }); }; } }
export function f577() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new Error("x", { cause: e, ...opts }); } } }
export function f578() { try { a(); } catch (cause) { { let e = 1; throw new Error("x", { cause: e, ...opts }); } } }
export function f579() { try { a(); } catch (cause) { class Q { static { throw new Error("x", { cause: e, ...opts }); } } } }
export function f580() { try { a(); } catch (cause) { throw Error("x"); } }
export function f581() { try { a(); } catch (cause) { const f = () => { throw Error("x"); }; } }
export function f582() { try { a(); } catch (cause) { try { y(); } catch (e) { throw Error("x"); } } }
export function f583() { try { a(); } catch (cause) { { let e = 1; throw Error("x"); } } }
export function f584() { try { a(); } catch (cause) { class Q { static { throw Error("x"); } } } }
export function f585() { try { a(); } catch (cause) { throw new TypeError("x"); } }
export function f586() { try { a(); } catch (cause) { const f = () => { throw new TypeError("x"); }; } }
export function f587() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new TypeError("x"); } } }
export function f588() { try { a(); } catch (cause) { { let e = 1; throw new TypeError("x"); } } }
export function f589() { try { a(); } catch (cause) { class Q { static { throw new TypeError("x"); } } } }
export function f590() { try { a(); } catch (cause) { throw new AggregateError([], "x"); } }
export function f591() { try { a(); } catch (cause) { const f = () => { throw new AggregateError([], "x"); }; } }
export function f592() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new AggregateError([], "x"); } } }
export function f593() { try { a(); } catch (cause) { { let e = 1; throw new AggregateError([], "x"); } } }
export function f594() { try { a(); } catch (cause) { class Q { static { throw new AggregateError([], "x"); } } } }
export function f595() { try { a(); } catch (cause) { throw new AggregateError([], "x", { cause: e }); } }
export function f596() { try { a(); } catch (cause) { const f = () => { throw new AggregateError([], "x", { cause: e }); }; } }
export function f597() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new AggregateError([], "x", { cause: e }); } } }
export function f598() { try { a(); } catch (cause) { { let e = 1; throw new AggregateError([], "x", { cause: e }); } } }
export function f599() { try { a(); } catch (cause) { class Q { static { throw new AggregateError([], "x", { cause: e }); } } } }
export function f600() { try { a(); } catch (cause) { throw new CustomError("x"); } }
export function f601() { try { a(); } catch (cause) { const f = () => { throw new CustomError("x"); }; } }
export function f602() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new CustomError("x"); } } }
export function f603() { try { a(); } catch (cause) { { let e = 1; throw new CustomError("x"); } } }
export function f604() { try { a(); } catch (cause) { class Q { static { throw new CustomError("x"); } } } }
export function f605() { try { a(); } catch (cause) { throw new Error(); } }
export function f606() { try { a(); } catch (cause) { const f = () => { throw new Error(); }; } }
export function f607() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new Error(); } } }
export function f608() { try { a(); } catch (cause) { { let e = 1; throw new Error(); } } }
export function f609() { try { a(); } catch (cause) { class Q { static { throw new Error(); } } } }
export function f610() { try { a(); } catch (cause) { throw new Error("x", opts); } }
export function f611() { try { a(); } catch (cause) { const f = () => { throw new Error("x", opts); }; } }
export function f612() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new Error("x", opts); } } }
export function f613() { try { a(); } catch (cause) { { let e = 1; throw new Error("x", opts); } } }
export function f614() { try { a(); } catch (cause) { class Q { static { throw new Error("x", opts); } } } }
export function f615() { try { a(); } catch (cause) { throw new Error("x", { ["cause"]: e }); } }
export function f616() { try { a(); } catch (cause) { const f = () => { throw new Error("x", { ["cause"]: e }); }; } }
export function f617() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new Error("x", { ["cause"]: e }); } } }
export function f618() { try { a(); } catch (cause) { { let e = 1; throw new Error("x", { ["cause"]: e }); } } }
export function f619() { try { a(); } catch (cause) { class Q { static { throw new Error("x", { ["cause"]: e }); } } } }
export function f620() { try { a(); } catch (cause) { throw new Error("x", { [k]: e }); } }
export function f621() { try { a(); } catch (cause) { const f = () => { throw new Error("x", { [k]: e }); }; } }
export function f622() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new Error("x", { [k]: e }); } } }
export function f623() { try { a(); } catch (cause) { { let e = 1; throw new Error("x", { [k]: e }); } } }
export function f624() { try { a(); } catch (cause) { class Q { static { throw new Error("x", { [k]: e }); } } } }
export function f625() { try { a(); } catch (cause) { throw new Error("x", { [`cause`]: e }); } }
export function f626() { try { a(); } catch (cause) { const f = () => { throw new Error("x", { [`cause`]: e }); }; } }
export function f627() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new Error("x", { [`cause`]: e }); } } }
export function f628() { try { a(); } catch (cause) { { let e = 1; throw new Error("x", { [`cause`]: e }); } } }
export function f629() { try { a(); } catch (cause) { class Q { static { throw new Error("x", { [`cause`]: e }); } } } }
export function f630() { try { a(); } catch (cause) { throw new Error("x", { cause: e as Error }); } }
export function f631() { try { a(); } catch (cause) { const f = () => { throw new Error("x", { cause: e as Error }); }; } }
export function f632() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new Error("x", { cause: e as Error }); } } }
export function f633() { try { a(); } catch (cause) { { let e = 1; throw new Error("x", { cause: e as Error }); } } }
export function f634() { try { a(); } catch (cause) { class Q { static { throw new Error("x", { cause: e as Error }); } } } }
export function f635() { try { a(); } catch (cause) { throw new Error("x", {}); } }
export function f636() { try { a(); } catch (cause) { const f = () => { throw new Error("x", {}); }; } }
export function f637() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new Error("x", {}); } } }
export function f638() { try { a(); } catch (cause) { { let e = 1; throw new Error("x", {}); } } }
export function f639() { try { a(); } catch (cause) { class Q { static { throw new Error("x", {}); } } } }
export function f640() { try { a(); } catch (cause) { throw new SuppressedError(e, f, "x"); } }
export function f641() { try { a(); } catch (cause) { const f = () => { throw new SuppressedError(e, f, "x"); }; } }
export function f642() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new SuppressedError(e, f, "x"); } } }
export function f643() { try { a(); } catch (cause) { { let e = 1; throw new SuppressedError(e, f, "x"); } } }
export function f644() { try { a(); } catch (cause) { class Q { static { throw new SuppressedError(e, f, "x"); } } } }
export function f645() { try { a(); } catch (cause) { throw new Error("x", { cause() {} }); } }
export function f646() { try { a(); } catch (cause) { const f = () => { throw new Error("x", { cause() {} }); }; } }
export function f647() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new Error("x", { cause() {} }); } } }
export function f648() { try { a(); } catch (cause) { { let e = 1; throw new Error("x", { cause() {} }); } } }
export function f649() { try { a(); } catch (cause) { class Q { static { throw new Error("x", { cause() {} }); } } } }
export function f650() { try { a(); } catch (cause) { throw new Error(...args); } }
export function f651() { try { a(); } catch (cause) { const f = () => { throw new Error(...args); }; } }
export function f652() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new Error(...args); } } }
export function f653() { try { a(); } catch (cause) { { let e = 1; throw new Error(...args); } } }
export function f654() { try { a(); } catch (cause) { class Q { static { throw new Error(...args); } } } }
export function f655() { try { a(); } catch (cause) { throw new Error("x", ...rest); } }
export function f656() { try { a(); } catch (cause) { const f = () => { throw new Error("x", ...rest); }; } }
export function f657() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new Error("x", ...rest); } } }
export function f658() { try { a(); } catch (cause) { { let e = 1; throw new Error("x", ...rest); } } }
export function f659() { try { a(); } catch (cause) { class Q { static { throw new Error("x", ...rest); } } } }
export function f660() { try { a(); } catch (cause) { throw new window.Error("x"); } }
export function f661() { try { a(); } catch (cause) { const f = () => { throw new window.Error("x"); }; } }
export function f662() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new window.Error("x"); } } }
export function f663() { try { a(); } catch (cause) { { let e = 1; throw new window.Error("x"); } } }
export function f664() { try { a(); } catch (cause) { class Q { static { throw new window.Error("x"); } } } }
export function f665() { try { a(); } catch (cause) { throw new Error("x", { cause: (e) }); } }
export function f666() { try { a(); } catch (cause) { const f = () => { throw new Error("x", { cause: (e) }); }; } }
export function f667() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new Error("x", { cause: (e) }); } } }
export function f668() { try { a(); } catch (cause) { { let e = 1; throw new Error("x", { cause: (e) }); } } }
export function f669() { try { a(); } catch (cause) { class Q { static { throw new Error("x", { cause: (e) }); } } } }
export function f670() { try { a(); } catch (cause) { throw new Error("x", { cause: e, cause: 1 }); } }
export function f671() { try { a(); } catch (cause) { const f = () => { throw new Error("x", { cause: e, cause: 1 }); }; } }
export function f672() { try { a(); } catch (cause) { try { y(); } catch (e) { throw new Error("x", { cause: e, cause: 1 }); } } }
export function f673() { try { a(); } catch (cause) { { let e = 1; throw new Error("x", { cause: e, cause: 1 }); } } }
export function f674() { try { a(); } catch (cause) { class Q { static { throw new Error("x", { cause: e, cause: 1 }); } } } }
