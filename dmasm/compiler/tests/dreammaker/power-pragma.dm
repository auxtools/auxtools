// Guards: the power pragma affects subsequent squares and reciprocals but leaves multiplication and constant folding alone
// Builds: 516.1690-
#define SQUARE(x) x ** 2
#define POWER **
#define MODE(x) x
/proc/powers(x)
	var/y = SQUARE(x)
#pragma optimize POWER MODE(off)
	return list(y, SQUARE(x), x ** -1, x * x, 2 ** 2, 0 ** -1)
#pragma optimize ** on
/proc/later(x)
	return x ** 2
/proc/size(icon/i)
	return i.Size()
