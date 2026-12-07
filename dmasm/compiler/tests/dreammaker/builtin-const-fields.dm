// Guards: writes to and `del` of built-in variables that are constant on some types only, and reads of constant `/world` variables
/world
	view = 7
	icon_size = 32
/proc/k01(u)
	u:view = 1
	u:bound_x = 1
/proc/k02()
	del world.contents
/proc/k03(obj/O)
	del O.locs
/proc/k04(u)
	del u:locs
/proc/k05()
	return world.view + world.icon_size + world.cpu
/proc/k06(client/C)
	C.view = 5
	return C.bound_x + C.address
