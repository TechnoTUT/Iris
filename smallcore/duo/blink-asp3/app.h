#include <kernel.h>

#define BLINK_PRIORITY 10
#define BLINK_STACK    4096

#ifndef TOPPERS_MACRO_ONLY
extern void blink_task(EXINF exinf);
#endif
