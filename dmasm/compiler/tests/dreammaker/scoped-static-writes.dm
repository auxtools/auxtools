// Guards: in-place updates and `=` on `::` statics (evaluating or skipping the expression before `::`)
/datum/w
	var/static/n = 0
	var/static/list/sl
	var/static/datum/w/s
	var/datum/w/o
	var/x = 0
/obj/q
	var/static/m = 0
/proc/mk() as /datum/w
	return new /datum/w
/proc/f()
	return 1
/proc/w01()
	mk()::n++
/proc/w02()
	mk()::n += 1
/proc/w03()
	mk()::n--
/proc/w04()
	++mk()::n
/proc/w05()
	return mk()::n++
/proc/w06()
	mk()::n -= 1
/proc/w07()
	mk()::n |= 1
/proc/w08()
	mk()::n = 5
/proc/w09()
	return mk()::n
/proc/w10(datum/w/a)
	a::n++
/proc/w11()
	/datum/w::n++
/proc/w12()
	/obj/q::m += 2
/proc/w13()
	mk()::n += f()
/proc/w14()
	mk()::n ||= 1
/proc/w15()
	mk()::n &&= 1
/proc/w16()
	mk()::n := 1
/proc/w17(datum/w/a)
	a.o::n++
/proc/w18()
	mk().o::n++
/proc/w19()
	mk()::s::n++
/proc/w20()
	mk()::sl[1]++
/proc/w21()
	mk()::s.x += 1
/proc/w22()
	return mk()::n += 1
/proc/w23()
	var/v = mk()::n++
	return v
/proc/w24()
	return ++mk()::n
/proc/w25(datum/w/a)
	return a::n ? a::n++ : 0
/proc/w26()
	return &mk()::n
/proc/w27()
	return -mk()::n
/proc/w28(list/l)
	for (mk()::n = 1; mk()::n < 3; mk()::n++)
		return
/proc/w29()
	(mk()::n) += 1
/proc/w30()
	mk()::n++
	return mk().x
/proc/w31(datum/w/a)
	a::n ||= f()
/proc/w32(datum/w/b)
	mk()::n &&= b.x
/proc/w33(datum/w/a, datum/w/b)
	return (a::n ||= b.x)
/proc/w34(datum/w/a)
	a::n &&= a.o.x
