// Guards: `catch` targets that need no evaluation: fields, statics, parenthesized names, `.`, `*` on a variable, and the operators, assignments, and initial values DreamMaker skips
var/gv = "start"
var/list/gl = list(1)
var/datum/t/gt
/datum/t
	var/n
	var/datum/t/p
	var/list/l
	var/static/s
	var/static/datum/t/sp
/datum/t/proc/g()
	return src
/proc/f()
	return 1
/proc/c01(datum/t/a)
	try
		throw "thrown"
	catch(a.n)
/proc/c02(datum/t/a)
	try
		throw "thrown"
	catch(a.p.n)
/proc/c03(a)
	try
		throw "thrown"
	catch(a:n)
/proc/c04(datum/t/a)
	try
		throw "thrown"
	catch(a.p:n)
/datum/t/proc/c05()
	try
		throw "thrown"
	catch(src.n)
/proc/c06()
	try
		throw "thrown"
	catch(usr.name)
/proc/c07()
	try
		throw "thrown"
	catch(gt.n)
/proc/c08()
	try
		throw "thrown"
	catch(global.gt.n)
/proc/c09()
	try
		throw "thrown"
	catch(global.gv)
/proc/c10()
	try
		throw "thrown"
	catch(::gv)
/proc/c11()
	try
		throw "thrown"
	catch((gv))
/proc/c12(datum/t/a)
	try
		throw "thrown"
	catch(((a.n)))
/proc/c13()
	try
		throw "thrown"
	catch(.)
/proc/c14()
	try
		throw "thrown"
	catch((.))
/proc/c15(datum/t/a)
	try
		throw "thrown"
	catch(a::s)
/proc/c16()
	try
		throw "thrown"
	catch(/datum/t::s)
/datum/t/proc/c17()
	try
		throw "thrown"
	catch(src::s)
/proc/c18(p)
	try
		throw "thrown"
	catch(*p)
/proc/c19(p)
	try
		throw "thrown"
	catch(*(p))
/proc/c20(a)
	try
		throw "thrown"
	catch(-a)
/proc/c21(a)
	try
		throw "thrown"
	catch(!a)
/proc/c22(a)
	try
		throw "thrown"
	catch(~a)
/proc/c23(a)
	try
		throw "thrown"
	catch(a++)
/proc/c24(a)
	try
		throw "thrown"
	catch(--a)
/proc/c25(a)
	try
		throw "thrown"
	catch(-(-a))
/proc/c26(datum/t/a)
	try
		throw "thrown"
	catch(-a.n)
/proc/c27(datum/t/a)
	try
		throw "thrown"
	catch(a.n++)
/proc/c28(a)
	try
		throw "thrown"
	catch(a = 1)
/proc/c29(a)
	try
		throw "thrown"
	catch(a += 1)
/proc/c30(a, b)
	try
		throw "thrown"
	catch(a = b = 2)
/proc/c31(a)
	try
		throw "thrown"
	catch((a = 1))
/proc/c32(datum/t/a)
	try
		throw "thrown"
	catch(a.n = f())
/proc/c33()
	try
		throw "thrown"
	catch(var/e = f())
/proc/c34()
	try
		throw "thrown"
	catch(::gv)
/proc/c35()
	try
		throw "thrown"
	catch(*::gv)
/proc/c36()
	try
		throw "thrown"
	catch(::gt::s)
/proc/c37()
	try
		throw "thrown"
	catch(var.e)
/proc/c38()
	try
		throw "thrown"
	catch(var:e)
/proc/c39()
	try
		throw "thrown"
	catch(var/datum/t/e = new)
/proc/c40()
	try
		throw "thrown"
	catch(var/e = e)
/proc/c41()
	try
		throw "thrown"
	catch(var/datum/t/e = e.n)
/proc/c42()
	try
		throw "thrown"
	catch(var/e = new)
/proc/c43()
	try
		throw "thrown"
	catch(var/e = locate() in gl)
/proc/c44(datum/t/a)
	try
		throw "thrown"
	catch((a.n) = new)
/proc/c45()
	try
		throw "thrown"
	catch(var./e)
/proc/c46()
	try
		throw "thrown"
	catch(var/:e)
/proc/c47(a)
	try
		throw "thrown"
	catch(a.)
/proc/c48(a)
	try
		throw "thrown"
	catch(a:)
/proc/c49(datum/t/a)
	try
		throw "thrown"
	catch(var/e = (a.type = 1))
/proc/c50()
	try
		throw "thrown"
	catch(var/e = z)
	var/z
	return z
