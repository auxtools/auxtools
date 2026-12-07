// Guards: the cache after the `istype()` check of a `for ... in` loop over a field chain, which DreamMaker keeps for the loop body
/datum/d
	var/y
	var/datum/d/n
	var/obj/o
/proc/t01(datum/d/a, list/l)
	for (a.n.o in l)
		world << a.n.y
/proc/t02(datum/d/a, list/l)
	for (a.o in l)
		world << a.y
/proc/t03(datum/d/a, list/l)
	for (a.n.n in l)
		world << a.n.n.y
