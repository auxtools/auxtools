// Guards: `catch(x)` without `var/` assigning to existing locals, parameters, `src` variables, globals, `usr`, and `args`
var/gv = "start"
/datum/t
	var/n
/proc/c01()
	try
		throw "thrown"
	catch(gv)
	return gv
/proc/c02()
	var/e = "none"
	try
		throw "thrown"
	catch(e)
	return e
/datum/t/proc/c03()
	try
		throw "thrown"
	catch(n)
	return n
/proc/c04(a)
	try
		throw "thrown"
	catch(a)
	return a
/proc/c04b()
	var/static/s
	try
		throw "thrown"
	catch(s)
	return s
/proc/c05()
	for (var/i in 1 to 2)
		var/e
		try
			throw i
		catch(e)
/proc/c06()
	try
		throw "thrown"
	catch(usr)
	return usr
/proc/c07()
	try
		throw "thrown"
	catch(args)
	return args
