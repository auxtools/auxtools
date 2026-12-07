// Guards: `catch` parameters inside a built-in proc call with one argument, which DreamMaker stores into the argument
var/gv = "start"
var/datum/t/gt
/datum/t
	var/n
	var/datum/t/p
	var/list/l
	var/static/sp
/datum/t/proc/g()
	return src
/proc/f()
	return 1
/datum/t/proc/c01(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(list(q))
/datum/t/proc/c02(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(list(q,))
/datum/t/proc/c03(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(length(L))
/datum/t/proc/c04(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(initial(a.n))
/datum/t/proc/c05(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(initial(n))
/datum/t/proc/c06(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(nameof(q))
/datum/t/proc/c07(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(istype(a.n))
/datum/t/proc/c08(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(arglist(L))
/datum/t/proc/c09(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(locate(q))
/datum/t/proc/c10(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(input(q))
/datum/t/proc/c11(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(min(q))
/datum/t/proc/c12(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(abs(q))
/datum/t/proc/c13(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(text(q))
/datum/t/proc/c14(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(isnull(q))
/datum/t/proc/c15(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(pick(q))
/datum/t/proc/c16(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(rand(q))
/datum/t/proc/c17(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(call(q)())
/datum/t/proc/c18(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(new q)
/datum/t/proc/c19(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(image(q))
/datum/t/proc/c20(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(get_dist(q))
/datum/t/proc/c21(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(list(list(q)))
/datum/t/proc/c22(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(list(-q))
/datum/t/proc/c23(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(list((q)))
/datum/t/proc/c24(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(list(q++))
/datum/t/proc/c25(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(list(*q))
/datum/t/proc/c26(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(list(a.n = 1))
/datum/t/proc/c27(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(-list(q))
/datum/t/proc/c28(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(list(q) = 1)
/datum/t/proc/c29(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(length(::gv))
/datum/t/proc/c30(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(list(.))
/datum/t/proc/c31(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(list(src))

// Guards: `catch` parameters declaring a variable inside parentheses, operators, assignments, or built-in proc calls, after `.`, or with list sizes
var/gv = "start"
var/datum/t/gt
/datum/t
	var/n
	var/datum/t/p
	var/list/l
	var/static/sp
/datum/t/proc/g()
	return src
/proc/f()
	return 1
/datum/t/proc/c01(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch((var/e))
/datum/t/proc/c02(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(-(var/e))
/datum/t/proc/c03(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch((var/e)++)
/datum/t/proc/c04(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(list((var/e)))
/datum/t/proc/c05(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(((var/e)))
/datum/t/proc/c06(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch((var/e = 1))
/datum/t/proc/c07(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(*(var/e))
/datum/t/proc/c08(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch((var/e) = 1)
/datum/t/proc/c09(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(var/e.)
/datum/t/proc/c10(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(var/e = list(var/z))
/datum/t/proc/c11(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(var/static/e2)
/datum/t/proc/c12(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch((var/static/e3))
/datum/t/proc/c13(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(var.e4)
/datum/t/proc/c14(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(var:e5)
/datum/t/proc/c15(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(var/datum.e6)
/datum/t/proc/c16(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(var.list.e7)
/datum/t/proc/c17(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(var/static)
/datum/t/proc/c18(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(var/tmp)

// Guards: `catch` parameters ending in a separator, `..`, or `;`, and `catch(;)`
var/gv = "start"
var/datum/t/gt
/datum/t
	var/n
	var/datum/t/p
	var/list/l
	var/static/sp
/datum/t/proc/g()
	return src
/proc/f()
	return 1
/datum/t/proc/c01(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(a.n.)
/datum/t/proc/c02(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(a.n:)
/datum/t/proc/c03(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(a.p.)
/datum/t/proc/c04(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(a.p.n.)
/datum/t/proc/c05(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(q.)
/datum/t/proc/c06(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(a..)
/datum/t/proc/c07(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(a.n..)
/datum/t/proc/c08(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(q;)
/datum/t/proc/c09(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(q;;)
/datum/t/proc/c10(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(var/e;)
/datum/t/proc/c11(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(a.n;)
/datum/t/proc/c12(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(a.n.;)
/datum/t/proc/c13(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(;)

// Guards: `catch` parameters that need evaluating, which DreamMaker stores through whatever the cache last held, and `null`, `..()`, and clean `*` targets
var/gv = "start"
var/datum/t/gt
/datum/t
	var/n
	var/datum/t/p
	var/list/l
	var/static/sp
/datum/t/proc/g()
	return src
/proc/f()
	return 1
/datum/t/proc/c01(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(L[1])
/datum/t/proc/c02(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(a.l[1])
/datum/t/proc/c03(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(L[i++])
/datum/t/proc/c04(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(a.g().n)
/datum/t/proc/c05(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch((a).n)
/datum/t/proc/c06(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(L[1].n)
/datum/t/proc/c07(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(::gt.n)
/datum/t/proc/c08(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(::gt.p.n)
/datum/t/proc/c09(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(::gt:n)
/datum/t/proc/c10(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(a?.n)
/datum/t/proc/c11(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(L?[1])
/datum/t/proc/c12(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(*a.n)
/datum/t/proc/c13(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(*L[1])
/datum/t/proc/c14(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(*.)
/datum/t/proc/c15(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(*global.gv)
/datum/t/proc/c16(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(*n)
/datum/t/proc/c17(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(null)
/datum/t/proc/c18(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(..())
/datum/t/proc/c19(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(args[1])
/datum/t/proc/c20(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(vars["n"])
/datum/t/proc/c21(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(list(q)[1])
/datum/t/proc/c22(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(list(q).len)
/datum/t/proc/c23(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(var/list/e8[3])
/datum/t/proc/c24(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(var/e9[])
/datum/t/proc/c25(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch((var/datum/t/e10).n)
/datum/t/proc/c26(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(length(L[1]))
/datum/t/proc/c27(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(length(a?.n))
/datum/t/proc/c28(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(length(*a.n))

/datum/t/proc/c29(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(a?.p.n)
/datum/t/proc/c30(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(a?.p?.n)
/datum/t/proc/c31(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(a.p?.n)
/datum/t/proc/c32(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(L?[1].n)
/datum/t/proc/c33(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(a?.p[1])
/datum/t/proc/c34(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(a.p?.l[1])
/datum/t/proc/c35(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(::gt?.n)
/datum/t/proc/c36(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(a?:n)
/datum/t/proc/c37(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(a?.g().n)
/datum/t/proc/c38(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(a?.p:n)
/datum/t/proc/c39(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(::gt.p?.n)
// Guards: `catch(*&q)`, which DreamMaker stores through `cache_key` from 516.1668
// Builds: 516.1668-516.1689
var/gv = "start"
var/datum/t/gt
/datum/t
	var/n
	var/datum/t/p
	var/list/l
	var/static/sp
/datum/t/proc/g()
	return src
/proc/f()
	return 1
/datum/t/proc/c01(datum/t/a, list/L, q, i)
	try
		throw "thrown"
	catch(*&q)
