// Guards: in-place updates and `=` on `::` statics, and `del` of `::` statics and chains through them
/datum/w
	var/static/n = 0
	var/static/list/sl
	var/static/datum/w/s
	var/const/c = 3
	var/datum/w/o
	var/datum/w/d
	var/datum/w/v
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
/proc/d01(datum/w/a)
	del a::s
/proc/d02(datum/w/a)
	del a::s.d
/proc/d03()
	del mk()::s
/proc/d04()
	del mk()::s.d
/proc/d05()
	del /datum/w::s
/proc/d06(datum/w/a)
	del a.o::s
/proc/d07(datum/w/a)
	del a::s.d.o
/proc/d08(datum/w/a)
	del a::s::s
/proc/d09(datum/w/a)
	del a::sl[1]
/proc/d10(datum/w/a)
	del (a::s)
/proc/d11(datum/w/a)
	del a::s:d
/proc/d12(datum/w/a)
	del a::v.d
/proc/d13(datum/w/a)
	del a::s.type
/datum/w/proc/d14()
	del src::s
/proc/d15(datum/w/a)
	del a::c
/proc/d16(datum/w/a)
	del a.o::c
