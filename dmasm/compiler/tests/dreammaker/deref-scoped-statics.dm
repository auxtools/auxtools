// Guards: `*` reading `::` statics and fields reached through a call, list element, or `::` static
/datum/w
	var/v
	var/x
	var/d
	var/datum/w/o
	var/list/l
	var/static/sv
	var/static/n = 4
	var/static/datum/w/s
/datum/w/proc/g(q) as /datum/w
	return src
/proc/mk() as /datum/w
	return new /datum/w
/proc/f()
	return 1
var/gp
var/list/gl
/proc/t01(datum/w/a, datum/w/b, list/l, p, i)
	return *a::sv
/proc/t02(datum/w/a, datum/w/b, list/l, p, i)
	return *a.o::sv
/proc/t03(datum/w/a, datum/w/b, list/l, p, i)
	return */datum/w::sv
/proc/t04(datum/w/a, datum/w/b, list/l, p, i)
	return *mk()::sv
/proc/t05(datum/w/a, datum/w/b, list/l, p, i)
	return *a.g().v
/proc/t06(datum/w/a, datum/w/b, list/l, p, i)
	return *mk().v
/proc/t07(datum/w/a, datum/w/b, list/l, p, i)
	return *a::s.v
/proc/t08(datum/w/a, datum/w/b, list/l, p, i)
	return *a.o::s.v
/proc/t09(datum/w/a, datum/w/b, list/l, p, i)
	return *a.l[1].v
/proc/t10(datum/w/a, datum/w/b, list/l, p, i)
	return -*a.g().v
// Guards: `*` assigning `::` statics and fields of call results before 516.1668
// Builds: -516.1667
/datum/w
	var/v
	var/x
	var/d
	var/datum/w/o
	var/list/l
	var/static/sv
	var/static/n = 4
	var/static/datum/w/s
/datum/w/proc/g(q) as /datum/w
	return src
/proc/mk() as /datum/w
	return new /datum/w
/proc/f()
	return 1
var/gp
var/list/gl
/proc/t01(datum/w/a, datum/w/b, list/l, p, i)
	*a::sv = 1
/proc/t02(datum/w/a, datum/w/b, list/l, p, i)
	*a.g().v = 3
/proc/t03(datum/w/a, datum/w/b, list/l, p, i)
	*mk().v = 1
// Guards: `*` updating `::` statics and fields of call results with `+=` and `++` from 516.1668
// Builds: 516.1668-
/datum/w
	var/v
	var/x
	var/d
	var/datum/w/o
	var/list/l
	var/static/sv
	var/static/n = 4
	var/static/datum/w/s
/datum/w/proc/g(q) as /datum/w
	return src
/proc/mk() as /datum/w
	return new /datum/w
/proc/f()
	return 1
var/gp
var/list/gl
/proc/t01(datum/w/a, datum/w/b, list/l, p, i)
	*a::sv += 1
/proc/t02(datum/w/a, datum/w/b, list/l, p, i)
	(*a::sv)++
/proc/t03(datum/w/a, datum/w/b, list/l, p, i)
	*a.g().v += 3
/proc/t04(datum/w/a, datum/w/b, list/l, p, i)
	(*a.g().v)++
// Guards: `*` assigning `::` statics and fields reached through a call, list element, or `::` static from 516.1673
// Builds: 516.1673-
/datum/w
	var/v
	var/x
	var/d
	var/datum/w/o
	var/list/l
	var/static/sv
	var/static/n = 4
	var/static/datum/w/s
/datum/w/proc/g(q) as /datum/w
	return src
/proc/mk() as /datum/w
	return new /datum/w
/proc/f()
	return 1
var/gp
var/list/gl
/proc/t01(datum/w/a, datum/w/b, list/l, p, i)
	*a::sv = 1
/proc/t02(datum/w/a, datum/w/b, list/l, p, i)
	*a.g().v = 3
/proc/t03(datum/w/a, datum/w/b, list/l, p, i)
	*mk().v = 1
/proc/t04(datum/w/a, datum/w/b, list/l, p, i)
	*a::s.v = 1
/proc/t05(datum/w/a, datum/w/b, list/l, p, i)
	*a.l[1].v = 3
/proc/t06(datum/w/a, datum/w/b, list/l, p, i)
	*a::s.o.v = 1
