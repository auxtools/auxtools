// Guards: range loops (`for (X = A to B)`, `for (X in A to B)`) storing the counter in a field, `::` static, `global.x`, pointer, `null`, or other place
/datum/w
	var/y
	var/datum/w/n
	var/list/l
	var/static/s
	var/static/datum/w/sd
	proc/m()
		for (src.y = 1 to 3)
			world << y
	proc/g()
		return src
/proc/f()
	return new /datum/w
var/gp
/proc/t01(datum/w/a, list/l)
	for (a.y = 1 to 3)
		world << a.y
/proc/t02(datum/w/a, list/l)
	for (a.y in 1 to 3)
		world << a.y
/proc/t03(datum/w/a, list/l)
	for (a.y in 1 to 3 step 1)
		world << a.y
/proc/t04(datum/w/a, list/l)
	for (a.y as num in 1 to 3)
		world << a.y
/proc/t05(datum/w/a, list/l)
	for (a::s = 1 to 3)
		world << 1
/proc/t06(datum/w/a, list/l)
	for (a.n.y = 1 to 3)
		world << a.n.y
/proc/t07(datum/w/a, list/l)
	for (global.gp = 1 to 3)
		world << gp
/proc/t08(datum/w/a, list/l)
	for (a.y = 1 to 3 step 2)
		world << a.y
/proc/t09(datum/w/a, list/l)
	for (a.y = 1 to 3)
		world << a.n.y
/proc/t10(datum/w/a, list/l)
	for (/datum/w::s = 1 to 3)
		world << 1
/proc/t11(datum/w/a, list/l)
	for ((a.y) = 1 to 3)
		world << 1
/proc/t12(datum/w/a, list/l)
	for (a:y = 1 to 3)
		world << 1
/proc/t13(datum/w/a, list/l)
	var/x = 0
	var/p = &x
	for (*p = 1 to 3)
		world << x
/proc/t14(datum/w/a, list/l)
	for (null = 1 to 3)
		world << 1
/proc/t15(datum/w/a, list/l)
	for (a.y = 1 to 3)
		world << a.y
	world << a.y
/proc/t16(datum/w/a, list/l)
	for (a.n.y = 1 to 3)
		world << 1
	world << a.n.y
/proc/t17(datum/w/a, list/l)
	for (usr.x = 1 to 3)
		world << 1
/proc/t18(datum/w/a, list/l)
	for (a.y = 1 to 3)
		continue
/proc/t19(datum/w/a, list/l)
	for (a.y = a.n.y to a.y)
		world << a.y
/proc/t20(datum/w/a, list/l)
	for (a::sd.y = 1 to 3)
		world << 1
/proc/t21(datum/w/a, list/l)
	for (a.n:y in 1 to 3)
		world << a.y
/proc/t22(datum/w/a, list/l)
	for (a.y = 1 to 3)
		for (a.n.y = 1 to 3)
			world << a.y
/proc/t23(datum/w/a, list/l)
	for (null in 1 to 3)
		world << 1
/proc/t24(datum/w/a, list/l)
	for (a::y = 1 to 3)
		world << a.y
/proc/t25(datum/w/a, list/l)
	for (a.n::y in 1 to 3)
		world << a.n.y
// Guards: range loops whose variable needs code before the store (a list element, a call result, or, before 516.1668, the fields under `*`), which DreamMaker leaves out (a BYOND bug that dmasm reproduces)
// Known -516.1667: /proc/t11  before 516.1668 both compilers store a `*a.l[1]` or `*a.n.l[1]` range variable through the stale cache (dmasm deliberately, with a warning), and they differ only in a following body read of the receiver's fields, where DreamMaker reads from the stale cache while dmasm loads the receiver
// Known -516.1667: /proc/t12  before 516.1668 both compilers store a `*a.l[1]` or `*a.n.l[1]` range variable through the stale cache (dmasm deliberately, with a warning), and they differ only in a following body read of the receiver's fields, where DreamMaker reads from the stale cache while dmasm loads the receiver
/datum/w
	var/y
	var/datum/w/n
	var/list/l
	proc/g()
		return src
/proc/f()
	return new /datum/w
/proc/t01(datum/w/a, list/l)
	for (l[1] = 1 to 3)
		world << l[1]
/proc/t02(datum/w/a, list/l)
	for (a.l[2] in 1 to 3 step 2)
		world << 1
/proc/t03(datum/w/a, list/l)
	for (f().y = 1 to 3)
		world << 1
/proc/t04(datum/w/a, list/l)
	for (a.g().y = 1 to 3)
		world << 1
/proc/t05(datum/w/a, list/l)
	for (a.l[a.y] = 1 to 3)
		world << 1
/proc/t06(datum/w/a, list/l)
	for (*a.y = 1 to 3)
		world << 1
/proc/t07(datum/w/a, list/l)
	for (a.g().l[1] = 1 to 3)
		world << 1
/proc/t08(datum/w/a, list/l)
	for (*a.n.y in 1 to 3)
		world << 1
/proc/t09(datum/w/a, datum/w/b)
	world << b.y
	for (*a.y = 1 to 2)
		var/r = a.n
		world << r
/proc/t10(datum/w/a, datum/w/b)
	world << b.y
	for (*a.n.y in 1 to 2 step 1)
		world << a.n.n
		world << a.n
/proc/t11(datum/w/a)
	world << a.n.y
	for (*a.l[1] = 1 to 3)
		world << a.y
/proc/t12(datum/w/a)
	for (*a.n.l[1] in 1 to 3)
		world << a.n.y
	world << a.n.y
// Guards: range variables and key-value values under `*` that DreamMaker accepts from 516.1668: a built-in proc's result, and a proc's result reached through parentheses
// Builds: 516.1668-
/datum/w
	var/y
	proc/g()
		return src
/proc/t01(list/l)
	for (*length(l) = 1 to 3)
		world << 1
/proc/t02(datum/w/a)
	for (*(a).g() = 1 to 3)
		world << 1
/proc/t03(datum/w/a)
	for (*istype(a) in 1 to 3)
		world << 1
/proc/t04(datum/w/a, list/l)
	var/b
	for (b, *sqrt(b) in l)
		world << 1
/proc/t05(datum/w/a, list/l)
	var/b
	for (b, *(a).g() in l)
		world << 1
