// Guards: `x:bounds` and `x:vis_flags` on an /atom search its subtypes, because /atom declares neither (`bounds` is a /atom/movable var, `vis_flags` a /turf and /atom/movable one)
/turf/zt/var/static/bounds = 1
/area/zt/var/static/vis_flags = 2
/proc/t01(atom/x)
	return x:bounds
/proc/t02(atom/x)
	return x:vis_flags
/proc/t03(atom/movable/x)
	return x:bounds + x:vis_flags
/proc/t04(turf/x)
	return x:vis_flags
// Guards: before BYOND 516 there is no built-in `pixloc`, so a declared one is written through an /atom like any var
// Builds: -515.1647
/atom/movable/var/pixloc
/obj/var/icon_w = 1
/proc/t05(atom/a)
	a:pixloc = null
	return a:icon_w
// Guards: before BYOND 516, /alist, /callee, /pixloc, and /vector are ordinary root types under /datum, and a global `lerp()` is a proc of the code
// Builds: -515.1647
/alist/var/static/v0 = 0
/zz/var/v0 = 1
/vector/var/v1 = 1
/zz/var/static/v1 = 2
/proc/lerp(a, b, t)
	return a + (b - a) * t
/proc/t06(x)
	return x:v0 + x:v1
/proc/t07()
	return lerp(1, 2, 0.5)
/proc/t08()
	return list(/alist, /vector)
// Guards: before BYOND 516, `/sound` has no `atom` var, so `x:atom` finds the one code declares
// Builds: -515.1647
/datum/q/var/static/atom = 1
/proc/t09(x)
	return x:atom
