// Guards: key-value loops (`for (K, V in L)`) whose key or value is a field, `::` static, list element, `null`, or other place, and whose key is reached through safe access
// Builds: 516.1648-
// Known -516.1667: /proc/t30  before 516.1668 both compilers store a `*a.l[1]` key-value loop value through the stale cache (dmasm deliberately, with a warning), and they differ only in a following body read of the receiver's fields, where DreamMaker reads from the stale cache while dmasm loads the receiver
// Known 516.1670-: /proc/t30  from 516.1668 for keys and 516.1670 for values, DreamMaker leaves out the index and setup code of `*a.l[1]` in a key-value loop (the `*p[i]` bug), whereas dmasm stores to the indexed element and warns
// Known 516.1668-: /proc/t31  from 516.1668 for keys and 516.1670 for values, DreamMaker leaves out the index and setup code of `*a.l[1]` in a key-value loop (the `*p[i]` bug), whereas dmasm stores to the indexed element and warns
/datum/w
	var/y
	var/datum/w/n
	var/list/l
	var/static/s
	var/obj/o
	proc/g()
		return src
/proc/f()
	return new /datum/w
/proc/t01(datum/w/a, list/l)
	var/b
	for (l[1], b in l)
		world << 1
/proc/t02(datum/w/a, list/l)
	var/b
	for (b, l[1] in l)
		world << 1
/proc/t03(datum/w/a, list/l)
	for (a.y, a.n in l)
		world << a.y
/proc/t04(datum/w/a, list/l)
	for (a.n.y, a::s in l)
		world << 1
/proc/t05(datum/w/a, list/l)
	for (null, a.y in l)
		world << 1
/proc/t06(datum/w/a, list/l)
	var/b
	for (b, null in l)
		world << 1
/proc/t07(datum/w/a, list/l)
	for (a?.y, a.n in l)
		world << 1
/proc/t08(datum/w/a, list/l)
	for (a.o, a.y in l)
		world << 1
/proc/t09(datum/w/a, list/l)
	for (a.o as mob, a.y in l)
		world << 1
/proc/t10(datum/w/a, list/l)
	for (var/k, a.y in l)
		world << k
/proc/t11(datum/w/a, list/l)
	for (f().y, a.l[2] in l)
		world << 1
/proc/t12(datum/w/a, list/l)
	for (a.l[1], a.l[2] in l)
		world << 1
/proc/t13(datum/w/a, list/l)
	var/b
	for (a.n, b in l)
		world << 1
	world << a.n
/proc/t14(datum/w/a, list/l)
	var/b
	for (b, a.n.y in l)
		world << a.n.y
/proc/t15(datum/w/a, list/l)
	var/b
	for (b, a.y in l)
		world << a.y
/proc/t16(datum/w/a, list/l)
	var/b
	for ((a.n), b in l)
		world << 1
/proc/t17(datum/w/a, list/l)
	var/b
	for (*a.y, b in l)
		world << 1
/proc/t18(datum/w/a, list/l)
	var/b
	for (a?.n?.y, b in l)
		world << 1
/proc/t19(datum/w/a, list/l)
	for (a.y, a.n.y in l)
		world << 1
/proc/t20(datum/w/a, list/l)
	for (l?[1], a.y in l)
		world << 1
/proc/t21(datum/w/a, list/l)
	for (a.g().y, a.n in l)
		world << 1
/proc/t22(datum/w/a, list/l)
	var/b
	for (a.n, b)
		world << 1
/proc/t23(datum/w/a, list/l)
	for (var/datum/w/k, a.y in l)
		world << k
/proc/t24(datum/w/a, list/l)
	for (a.y, a.n in l)
		for (a.n.y, a.y in l)
			world << a.y
/proc/t25(datum/w/a, list/l)
	for (a.n, a.n.y in l)
		world << a.n.y
/datum/w/proc/t26(list/l)
	for (y, n in l)
		world << y
/datum/w/proc/t27(list/l)
	for (src.n, src.y in l)
		world << n
/proc/t28(datum/w/a, datum/w/b, list/l)
	world << b.y
	for (var/k, *a.y in l)
		var/r = a.n
		world << r
/proc/t29(datum/w/a, list/l)
	var/b
	for (b, a::y in l)
		world << a.y
/proc/t30(datum/w/a, list/l)
	var/b
	for (b, *a.l[1] in l)
		world << a.y
	world << a.n
/proc/t31(datum/w/a, list/l)
	var/b
	for (*a.l[1], b in l)
		world << a.y
